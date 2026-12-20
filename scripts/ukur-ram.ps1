# Total RAM See + semua proses turunannya (WebView2), rata-rata 5 sampel.
param([int]$Sampel = 5)
$hasil = foreach ($i in 1..$Sampel) {
    $semua = Get-CimInstance Win32_Process
    $ids = @($semua | Where-Object Name -like 'see*task*reminder*' | ForEach-Object ProcessId)
    if (-not $ids) { Write-Error 'See tidak berjalan.'; exit 1 }
    $antrean = $ids
    while ($antrean) {
        $antrean = @($semua | Where-Object { $antrean -contains $_.ParentProcessId -and $ids -notcontains $_.ProcessId } | ForEach-Object ProcessId)
        $ids += $antrean
    }
    $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains $_.IDProcess }
    [pscustomobject]@{
        Proses       = $ids.Count
        WorkingSetMB = ($perf | Measure-Object WorkingSet -Sum).Sum / 1MB
        PrivateWSMB  = ($perf | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
    }
    Start-Sleep -Seconds 1
}
'Proses: {0} | Working set: {1:N1} MB | Private working set: {2:N1} MB' -f $hasil[-1].Proses,
    ($hasil | Measure-Object WorkingSetMB -Average).Average,
    ($hasil | Measure-Object PrivateWSMB -Average).Average
