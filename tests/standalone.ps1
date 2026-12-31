# Test the standalone Windows package without modifying system services.
$ErrorActionPreference = 'Stop'
foreach ($path in 'deploy/visible.ps1','deploy/script.ps1','deploy/install-user.ps1') {
    $tokens = $null
    $errors = $null
    [void][System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $path).Path, [ref]$tokens, [ref]$errors)
    if ($errors) { throw $errors }
}
$base = Join-Path $env:TEMP ("Relay smoke " + [guid]::NewGuid())
New-Item -ItemType Directory -Path $base | Out-Null
try {
    $exe = Join-Path $base 'relay.exe'
    Copy-Item target/release/relay.exe $exe
    Add-Type -AssemblyName System.Drawing
    $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($exe)
    if (!$icon) { throw 'Relay icon missing' }
    $icon.Dispose()
    $bytes = [IO.File]::ReadAllBytes($exe)
    $png = [IO.File]::ReadAllBytes((Resolve-Path assets/relay.png))
    $latin = [Text.Encoding]::GetEncoding(28591)
    if (!$latin.GetString($bytes).Contains($latin.GetString($png))) { throw 'Missing 256px Fuse icon' }
    $version = & $exe --version
    if ($LASTEXITCODE -ne 0 -or $version -notlike 'relay *') { throw 'Standalone startup failed' }
    $global:LASTEXITCODE = 0
} finally { Remove-Item -LiteralPath $base -Force -Recurse }
