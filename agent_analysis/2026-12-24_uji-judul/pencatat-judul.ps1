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
        if (-not $proses -or ($Lewati -contains $proses)) { continue }
        $jenis = 'TERBUKA'
        if ($h -eq $depan) { $jenis = 'DEPAN' }
        Catat $jenis $proses $judul
    }
    Get-ChildItem -Path $recent -Filter '*.lnk' | Where-Object { $_.LastWriteTime -gt $mulai } | ForEach-Object {
        Catat 'RECENT' '-' $_.BaseName
    }
    Start-Sleep -Seconds 2
}
