# Test the standalone Windows package without modifying system services.
$ErrorActionPreference = 'Stop'
foreach ($path in 'deploy/visible.ps1','deploy/script.ps1','deploy/pair-firewall.ps1','deploy/install-user.ps1','deploy/openssh-windows.ps1') {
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
    $archive = (Resolve-Path vendor/OpenSSH-Win64.zip).Path
    $code = Get-Content -Raw deploy/openssh-windows.ps1
    # Redirect extraction and stub service detection. Never elevate or create a server.
    $code = $code.Replace("[Environment]::GetFolderPath('ProgramFiles')", '$env:RELAY_TEST_ROOT')
    $code = $code.Replace('$needClient = !(Get-Command ssh.exe -CommandType Application -ErrorAction SilentlyContinue)', '$needClient = $true')
    $script = Join-Path $base 'test-archive.ps1'
    Set-Content -LiteralPath $script -Value ('param($archive)' + "`n" + '$server = $false' + "`n" + $code)
    $env:RELAY_TEST_ROOT = $base
    foreach ($pass in 1,2) {
        powershell.exe -NoProfile -NonInteractive -File $script $archive
        if ($LASTEXITCODE -ne 0) { throw "Extraction failed $LASTEXITCODE" }
    }
    & (Join-Path $base 'Relay OpenSSH 10.4\ssh.exe') -V
    if ($LASTEXITCODE -ne 0) { throw 'Extracted ssh failed' }
    & (Join-Path $base 'Relay OpenSSH 10.4\sshd.exe') -V
    if ($LASTEXITCODE -ne 0) { throw 'Extracted sshd failed' }
    powershell.exe -NoProfile -NonInteractive -File $script $exe
    if ($LASTEXITCODE -ne 44) { throw 'Corrupt ZIP not rejected' }
    $log = Get-Content -Raw (Join-Path $base 'Relay OpenSSH Setup.log')
    if (!$log.Contains('Setup finished with code 0') -or !$log.Contains('Failure 44')) { throw 'Missing diagnostic events' }
    $global:LASTEXITCODE = 0
} finally { Remove-Item -LiteralPath $base -Force -Recurse }
