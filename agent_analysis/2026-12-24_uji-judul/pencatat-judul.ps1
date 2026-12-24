# Uji See v0.8.1: catat judul jendela dan daftar "file terakhir dibuka".
# Hasil: hasil-uji.txt di folder ini. Tetap di laptop, tidak dikirim ke mana pun.
# Berhenti: tutup jendela ini.
$ErrorActionPreference = 'SilentlyContinue'

# Judul aplikasi ini TIDAK dicatat (bisa berisi hal pribadi).
$Lewati = @('chrome', 'msedge', 'firefox', 'brave', 'opera', 'WhatsApp', 'WhatsApp.Root', 'Telegram',
    'Discord', 'slack', 'ms-teams', 'Teams', 'olk', 'OUTLOOK', 'thunderbird', 'KeePass', 'KeePassXC', '1Password', 'Bitwarden')

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class SeeJendela {
    delegate bool Cb(IntPtr hwnd, IntPtr p);
    [DllImport("user32.dll")] static extern bool EnumWindows(Cb cb, IntPtr p);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder t, int max);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    public static string Title(IntPtr hwnd) {
        StringBuilder s = new StringBuilder(512);
        GetWindowText(hwnd, s, s.Capacity);
        return s.ToString();
    }
    [StructLayout(LayoutKind.Sequential)] public struct Kunci { public Guid fmtid; public uint pid; }
    [StructLayout(LayoutKind.Sequential)] public struct Nilai { public ushort vt, a, b, c; public IntPtr p, p2; }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IToko { void Jumlah(out uint n); void KunciKe(uint i, out Kunci k); void Ambil(ref Kunci k, out Nilai v); }
    [DllImport("shell32.dll")] static extern int SHGetPropertyStoreForWindow(IntPtr hwnd, ref Guid iid, out IToko toko);
    [DllImport("ole32.dll")] static extern int PropVariantClear(ref Nilai v);
    public static string AppId(IntPtr hwnd) {
        Guid iid = new Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
        IToko toko;
        if (SHGetPropertyStoreForWindow(hwnd, ref iid, out toko) != 0) return "";
        Kunci k = new Kunci();
        k.fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
        k.pid = 5;
        Nilai v;
        toko.Ambil(ref k, out v);
        string s = v.vt == 31 ? Marshal.PtrToStringUni(v.p) : "";
        PropVariantClear(ref v);
        Marshal.ReleaseComObject(toko);
        return s;
    }
    public static List<IntPtr> All() {
        List<IntPtr> list = new List<IntPtr>();
        EnumWindows(delegate(IntPtr h, IntPtr p) { if (IsWindowVisible(h)) { list.Add(h); } return true; }, IntPtr.Zero);
        return list;
    }
}
'@

$hasil = Join-Path $PSScriptRoot 'hasil-uji.txt'
$recent = Join-Path $env:APPDATA 'Microsoft\Windows\Recent'
$mulai = Get-Date
$sudah = @{}
$shell = New-Object -ComObject WScript.Shell

function Catat($jenis, $proses, $teks) {
    $kunci = "$jenis|$proses|$teks"
    if (-not $sudah.ContainsKey($kunci)) {
        $sudah[$kunci] = $true
        $baris = "{0}`t{1}`t{2}`t{3}" -f (Get-Date -Format 'HH:mm:ss'), $jenis, $proses, $teks
        Add-Content -Path $hasil -Value $baris -Encoding UTF8
        Write-Host $baris
    }
}

Add-Content -Path $hasil -Value "=== Mulai $(Get-Date -Format 's') ===" -Encoding UTF8
Write-Host 'Sedang mencatat. Kerjakan langkah ujinya, lalu tutup jendela ini.'

while ($true) {
    $depan = [SeeJendela]::GetForegroundWindow()
    foreach ($h in [SeeJendela]::All()) {
        $judul = [SeeJendela]::Title($h)
        if (-not $judul) { continue }
        $idProses = [uint32]0
        [void][SeeJendela]::GetWindowThreadProcessId($h, [ref]$idProses)
        $proses = (Get-Process -Id $idProses).ProcessName
        if (-not $proses) { continue }
        $app = [SeeJendela]::AppId($h)
        # Chat: hanya nama proses dan tanda aplikasinya, judulnya tidak dicatat.
        if ("$proses $app $judul" -match 'whatsapp|basecamp') {
            $ada = $judul -match 'whatsapp|basecamp'
            $jenis = 'APP'; if ($h -eq $depan) { $jenis = 'APP-DEPAN' }
            Catat $jenis $proses "appid=$app ; judul memuat nama aplikasi: $ada"
            continue
        }
        if ($Lewati -contains $proses) { continue }
        $jenis = 'TERBUKA'
        if ($h -eq $depan) { $jenis = 'DEPAN' }
        Catat $jenis $proses $judul
    }
    Get-ChildItem -Path $recent -Filter '*.lnk' | Where-Object { $_.LastWriteTime -gt $mulai } | ForEach-Object {
        $tujuan = $shell.CreateShortcut($_.FullName).TargetPath
        Catat 'RECENT' '-' ("{0} -> {1} (ditulis {2:HH:mm:ss})" -f $_.BaseName, $tujuan, $_.LastWriteTime)
    }
    Start-Sleep -Seconds 2
}
