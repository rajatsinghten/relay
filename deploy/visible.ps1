$ErrorActionPreference = 'Stop'
if ([Diagnostics.Process]::GetCurrentProcess().SessionId -eq 0 -or ![Environment]::UserInteractive) {
    throw 'No interactive desktop. Start Relay in the signed-in Windows session.'
}
$launch = @'
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Relay -Name ConsoleWindow -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("kernel32.dll")] public static extern System.IntPtr GetConsoleWindow();
[System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr hwnd);
"@
$handle = [Relay.ConsoleWindow]::GetConsoleWindow()
if (!$handle -or ![Relay.ConsoleWindow]::IsWindowVisible($handle)) { exit 2 }
$request = Get-Content -Raw -Encoding UTF8 -LiteralPath $env:RELAY_LAUNCH | ConvertFrom-Json
$bytes = [Convert]::FromBase64String($request.source)
$arguments = @($request.args)
$program = $request.program
if ($request.runtime -eq 'command') {
    $target = Get-Command -Name $program -CommandType Application -ErrorAction Stop | Select-Object -First 1
    [IO.File]::WriteAllText($env:RELAY_READY, $handle.ToInt64().ToString())
    & $target.Source @arguments
    Write-Host "Process exit code $LASTEXITCODE"
    return
}
$ext = @{bash='sh';python='py';node='js';powershell='ps1'}[$request.runtime]
$scriptPath = Join-Path ([IO.Path]::GetTempPath()) ("relay-" + [guid]::NewGuid() + "." + $ext)
try {
    [IO.File]::WriteAllBytes($scriptPath, $bytes)
    [IO.File]::WriteAllText($env:RELAY_READY, $handle.ToInt64().ToString())
    if ($ext -eq 'ps1') { & $program -NoProfile -File $scriptPath @arguments }
    else { & $program $scriptPath @arguments }
    Write-Host "Process exit code $LASTEXITCODE"
} finally { Remove-Item -LiteralPath $scriptPath -Force }
'@
$encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($launch))
$p = Start-Process (Join-Path $PSHOME 'powershell.exe') -WorkingDirectory (Get-Location).Path -ArgumentList "-NoProfile -NoExit -EncodedCommand $encoded" -WindowStyle Normal -PassThru
for ($i=0; $i -lt 100; $i++) {
    if ($p.HasExited) { break }
    if (Test-Path -LiteralPath $env:RELAY_READY) {
        $handle = [IO.File]::ReadAllText($env:RELAY_READY)
        if ($handle) {
            @{pid=$p.Id;session_id=$p.SessionId;window_handle=[long]$handle;state='launched';visible=$true} | ConvertTo-Json -Compress
            exit 0
        }
    }
    Start-Sleep -Milliseconds 100
}
throw 'No visible console confirmed. Check desktop session and console host. Verify outcome before retrying.'
