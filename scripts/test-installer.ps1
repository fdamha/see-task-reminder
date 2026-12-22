# CI only: installs the public v0.5.0 (Tauri) and v0.6.2 (native) apps, upgrades them with the new
# installer the way their updaters do, and checks what is left behind. It changes this machine's registry and AppData.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Refusing to run outside CI: it installs and uninstalls the app.' }

$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$uninst = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\See Task Reminder'
$dir = "$env:LOCALAPPDATA\See Task Reminder"
$new = "$dir\See.exe"
$oldExe = "$dir\SeeTaskReminder.exe"   # native exe up to v0.6.2
$old = "$dir\see-task-reminder.exe"
$data = "$env:APPDATA\SeeTaskReminder"
$oldName = 'See Task Reminder'
$newName = 'See Task Reminder (native)'

function Assert($ok, $what) { if (-not $ok) { throw "FAILED: $what" } else { Write-Host "ok: $what" } }
function RunValue($name) { (Get-ItemProperty $run -Name $name -ErrorAction SilentlyContinue).$name }
function Exec($path, $arguments) {
    $p = Start-Process $path -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(180000)) { throw "$path timed out" }
    Assert ($p.ExitCode -eq 0) "$(Split-Path $path -Leaf) $arguments exit code $($p.ExitCode)"
}
function StopApp { Get-Process See, SeeTaskReminder -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1 }
$programs = [Environment]::GetFolderPath('Programs')
$desktop = [Environment]::GetFolderPath('Desktop')
# one entry and one shortcut of each kind, under the new name
function AssertNames($onDesktop) {
    $entries = @(Get-ChildItem (Split-Path $uninst) | ForEach-Object { Get-ItemProperty $_.PSPath } |
        Where-Object { $_.DisplayName -in 'See', $oldName })
    Assert ($entries.Count -eq 1 -and $entries[0].DisplayName -eq 'See') 'exactly one uninstall entry, named See'
    Assert (Test-Path "$programs\See.lnk") 'Start Menu shortcut named See'
    Assert (-not (Test-Path "$programs\$oldName.lnk")) 'no old Start Menu shortcut'
    Assert ((Test-Path "$desktop\See.lnk") -eq $onDesktop) "desktop shortcut present: $onDesktop"
    Assert (-not (Test-Path "$desktop\$oldName.lnk")) 'no old desktop shortcut'
    Assert (-not (Test-Path $oldExe)) 'old exe removed'
    Assert ((Get-Item $new).VersionInfo.FileDescription -eq 'See') 'exe is described as See'
}
function AssertNoShortcuts {
    foreach ($lnk in "$programs\See.lnk", "$programs\$oldName.lnk", "$desktop\See.lnk", "$desktop\$oldName.lnk") {
        Assert (-not (Test-Path $lnk)) "uninstall removed $lnk"
    }
}
function AddDesktopShortcut {
    $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut("$desktop\$oldName.lnk")
    $lnk.TargetPath = $new
    $lnk.Save()
}
function Uninstall {
    StopApp
    Exec "$dir\uninstall.exe" "/S _?=$dir"   # _?= makes it wait instead of copying itself away
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}

$legacy = Join-Path $env:RUNNER_TEMP 'legacy-setup.exe'
Invoke-WebRequest 'https://github.com/fdamha/see-task-reminder/releases/download/v0.5.0/See.Task.Reminder_0.5.0_x64-setup.exe' -OutFile $legacy
$previous = Join-Path $env:RUNNER_TEMP 'previous-setup.exe'
Invoke-WebRequest 'https://github.com/fdamha/see-task-reminder/releases/download/v0.6.2/SeeTaskReminder_0.6.2_x64-setup.exe' -OutFile $previous

# a fresh runner may not have these keys yet; never -Force an existing one, that wipes its values
foreach ($key in $run, $approved) { if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null } }

Write-Host '--- upgrade from v0.5.0 with autostart on'
Exec $legacy '/S'
Assert (Test-Path $old) 'v0.5.0 installed'
New-Item -ItemType Directory -Force $data | Out-Null
Set-Content "$data\sentinel.txt" 'keep me'
Set-Content "$data\cache.json" '{"ci_marker":"keep me"}'
Set-ItemProperty $run -Name $oldName -Value "`"$old`""

Exec $Setup '/P /UPDATE /R /ARGS'
Assert (Test-Path $new) 'native exe installed in the same folder'
Assert (-not (Test-Path $old)) 'Tauri exe removed'
Assert ($null -eq (RunValue $oldName)) 'old autostart value removed'
Assert ((RunValue $newName) -eq "`"$new`"") 'autostart moved to the new exe'
$version = (Select-String -Path "$PSScriptRoot/../proto-d2d/Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
Assert ((Get-ItemProperty $uninst).DisplayVersion -eq $version) "uninstall entry says $version"
Assert ((Get-Content "$data\sentinel.txt") -eq 'keep me') 'data folder kept'
Start-Sleep 8
Assert ($null -ne (Get-Process See -ErrorAction SilentlyContinue)) '/R started the app and it stayed up'
Assert ((Get-Content -Raw "$data\cache.json") -match 'ci_marker') 'cache.json kept'
AssertNames (Test-Path "$desktop\See.lnk")   # v0.5.0 decides whether there is a desktop one

Write-Host '--- update over a running native install'
Exec $Setup '/P /UPDATE /R'
Assert ((RunValue $newName) -eq "`"$new`"") 'still exactly one autostart value'
Uninstall
Assert (-not (Test-Path $new)) 'uninstalled'
Assert ($null -eq (RunValue $newName)) 'autostart removed by uninstall'
Assert (Test-Path "$data\sentinel.txt") 'data folder survives uninstall'
AssertNoShortcuts

Write-Host '--- update from v0.6.2 with a desktop shortcut'
# a silent v0.5.0 or v0.6.2 install may or may not add one; start from the case that must migrate
Exec $previous '/S'
Assert (Test-Path "$programs\$oldName.lnk") 'v0.6.2 installed under the old name'
Assert (Test-Path $oldExe) 'v0.6.2 exe present'
AddDesktopShortcut
Set-ItemProperty $run -Name $newName -Value "`"$oldExe`""
Start-Process $oldExe; Start-Sleep 5   # update over the running old exe
Exec $Setup '/P /UPDATE /R'
AssertNames $true
Assert ((RunValue $newName) -eq "`"$new`"") 'autostart kept'
Assert ($null -eq (RunValue $oldName)) 'no second autostart value'
Exec $Setup '/P /UPDATE /R'
AssertNames $true
Uninstall
AssertNoShortcuts

Write-Host '--- upgrade with autostart disabled in Task Manager'
Exec $legacy '/S'
Set-ItemProperty $run -Name $oldName -Value "`"$old`""
Set-ItemProperty $approved -Name $oldName -Value ([byte[]](3,0,0,0,0,0,0,0,0,0,0,0)) -Type Binary
Exec $Setup '/S'
Assert ($null -eq (RunValue $oldName)) 'old autostart value removed'
Assert ($null -eq (RunValue $newName)) 'disabled autostart stays off'
Uninstall

Write-Host '--- fresh install'
Exec $Setup '/S'
Assert (Test-Path $new) 'installed'
Assert ($null -eq (RunValue $newName)) 'autostart is off until the user ticks it'
AssertNames $false
Uninstall
