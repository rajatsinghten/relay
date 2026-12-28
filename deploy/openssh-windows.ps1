# The caller passes a fixed role before elevating this embedded script.
$ErrorActionPreference = 'Stop'
try {
    $client = Join-Path $env:SystemRoot 'System32\OpenSSH\ssh.exe'
    function Install-Component([string]$name) {
        $cap = Get-WindowsCapability -Online -Name $name
        if (!$cap) { throw "Windows cannot find $name in Optional Features." }
        if ($cap.State -ne 'Installed') {
            $result = Add-WindowsCapability -Online -Name $name
            if ($result.RestartNeeded) {
                Write-Host 'Restart Windows, then open Relay again.'
                exit 42
            }
        }
    }
    if (!(Test-Path -LiteralPath $client)) {
        Install-Component 'OpenSSH.Client~~~~0.0.1.0'
    }
    if (!(Test-Path -LiteralPath $client)) { throw 'OpenSSH client missing after installation.' }
    if ($server) {
        if (!(Get-Service sshd -ErrorAction SilentlyContinue)) {
            Install-Component 'OpenSSH.Server~~~~0.0.1.0'
        }
        $service = Get-Service sshd
        if ($service.StartType -eq 'Disabled') { Set-Service sshd -StartupType Manual }
        Start-Service sshd
        (Get-Service sshd).WaitForStatus('Running', [TimeSpan]::FromSeconds(20))
    }
    exit 0
} catch {
    Write-Host $_.Exception.Message
    Read-Host 'Press Enter to return to Relay'
    exit 1
}
