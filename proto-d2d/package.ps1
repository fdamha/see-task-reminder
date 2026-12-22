# Build the release exe and the installer into proto-d2d/dist. With TAURI_SIGNING_PRIVATE_KEY set,
# also sign it and write the latest.json that both the v0.5.0 updater and the native one read.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location $PSScriptRoot

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
cargo build --release

$makensis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $makensis) { $makensis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
New-Item -ItemType Directory -Force dist | Out-Null
$name = "SeeTaskReminder_${version}_x64-setup.exe"
$setup = Join-Path $PSScriptRoot "dist\$name"
& $makensis /V3 "/DVERSION=$version" "/DEXE=$PSScriptRoot\target\release\SeeTaskReminder.exe" "/DOUTFILE=$setup" installer.nsi

if ($env:TAURI_SIGNING_PRIVATE_KEY) {
    npx --yes "@tauri-apps/cli@2.12.6" signer sign --app-version $version $setup | Out-Null
    $asset = @{
        signature = (Get-Content -Raw "$setup.sig").Trim()
        url       = "https://github.com/fdamha/see-task-reminder/releases/download/v$version/$name"
    }
    @{
        version   = $version
        notes     = "See Task Reminder v$version"
        pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        platforms = @{ 'windows-x86_64' = $asset; 'windows-x86_64-nsis' = $asset }
    } | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8NoBOM dist\latest.json

    $env:SEE_ARTIFACT = $setup
    $env:SEE_ARTIFACT_SIG = "$setup.sig"
    cargo test --release -- --ignored --exact update::tests::verify_release_artifact
}
