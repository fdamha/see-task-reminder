# Ukur memori dan CPU prototipe: idle -> terbuka -> setelah ditutup.
# Jalankan setelah `cargo build --release`. Panel dibuka/ditutup lewat pesan WM_APP+1.
param([int]$Sampel = 10, [int]$Jeda = 3, [int]$DetikCpu = 30)
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
$app = Start-Process (Join-Path $PSScriptRoot 'target\release\proto-d2d.exe') -PassThru
try {
    Start-Sleep 5
    $hwnd = [U]::FindWindow('SeeProtoD2D', $null)
    if ($hwnd -eq [IntPtr]::Zero) { throw 'Jendela prototipe tidak ketemu' }

    function Measure-Fase($nama) {
        $v = for ($i = 0; $i -lt $Sampel; $i++) {
            $p = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($app.Id)"
            [pscustomobject]@{ PrivateWS = $p.WorkingSetPrivate / 1MB; Commit = $p.PrivateBytes / 1MB }
            Start-Sleep $Jeda
        }
        foreach ($m in 'PrivateWS', 'Commit') {
            $s = @($v.$m | Sort-Object)
            '{0,-10} {1,-9} median {2,6:N1} | min {3,6:N1} | max {4,6:N1} MB' -f $nama, $m, $s[[int][math]::Floor($s.Count / 2)], $s[0], $s[-1]
        }
    }
    function Measure-Cpu($nama) {
        $app.Refresh(); $a = $app.TotalProcessorTime
        Start-Sleep $DetikCpu
        $app.Refresh()
        '{0,-10} CPU {1:N0} ms dalam {2} detik' -f $nama, ($app.TotalProcessorTime - $a).TotalMilliseconds, $DetikCpu
    }
    function Switch-Panel { [void][U]::PostMessage($hwnd, 0x8001, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 2 }

    Measure-Fase 'idle'; Measure-Cpu 'idle'
    Switch-Panel
    Measure-Fase 'terbuka'; Measure-Cpu 'terbuka'
    # klik judul tugas pertama (koordinat fisik pada skala 100%) -> editor RichEdit, lalu Enter
    [void][U]::PostMessage($hwnd, 0x202, [IntPtr]::Zero, [IntPtr](138 * 65536 + 100)); Start-Sleep 2
    $pop = [U]::FindWindow('SeeProtoD2DEditor', $null)
    if ($pop -eq [IntPtr]::Zero) { throw 'Editor tidak muncul' }
    Measure-Fase 'editor'; Measure-Cpu 'editor'
    # klik di header: menutup editor seperti klik tempat lain
    [void][U]::PostMessage($hwnd, 0x202, [IntPtr]::Zero, [IntPtr](30 * 65536 + 100)); Start-Sleep 1
    Measure-Fase 'edit-usai'
    # scroll turun-naik lewat WM_MOUSEWHEEL: CPU selama scroll, lalu memori sesudahnya
    $app.Refresh(); $t0 = $app.TotalProcessorTime
    foreach ($delta in -120, 120, -120) {
        1..30 | ForEach-Object { [void][U]::PostMessage($hwnd, 0x20A, [IntPtr]($delta * 65536), [IntPtr]::Zero); Start-Sleep -Milliseconds 30 }
    }
    $app.Refresh(); '{0,-10} CPU {1:N0} ms untuk 90 langkah scroll' -f 'scroll', ($app.TotalProcessorTime - $t0).TotalMilliseconds
    Measure-Fase 'discroll'
    Switch-Panel
    Measure-Fase 'ditutup'; Measure-Cpu 'ditutup'
    1..20 | ForEach-Object { Switch-Panel }
    Measure-Fase '10x-buka'
} finally {
    Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
}
