# Relay passes a fixed role and a base64-encoded local MSI path.
$ErrorActionPreference = 'Stop'
try {
    $client = Get-Command ssh.exe -CommandType Application -ErrorAction SilentlyContinue
    $service = Get-Service sshd -ErrorAction SilentlyContinue
    if (!$client -or ($server -and !$service)) {
        if (!(Test-Path -LiteralPath $msi -PathType Leaf)) { exit 43 }
        # Keep the package locked against modification throughout validation and installation.
        $file = [IO.File]::Open($msi, 'Open', 'Read', 'Read')
        try {
            if ((Get-FileHash -InputStream $file -Algorithm SHA256).Hash -ne '788d8643464a01eb63640a2fd746f9ed23d106b5a901a35f88dc8cd40e446ac9') { exit 44 }
            $features = if ($server) { 'Client,Server' } else { 'Client' }
            $argsList = '/i "' + $msi + '" ADDLOCAL=' + $features + ' /qn /norestart'
            $p = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -ArgumentList $argsList -PassThru -Wait
            if ($p.ExitCode -in 1641,3010) { exit 42 }
            if ($p.ExitCode -ne 0) { exit $p.ExitCode }
        } finally { $file.Dispose() }
    }
    if ($server) {
        $service = Get-Service sshd
        if ($service.StartType -eq 'Disabled') { Set-Service sshd -StartupType Manual }
        Start-Service sshd
        (Get-Service sshd).WaitForStatus('Running', [TimeSpan]::FromSeconds(20))
    }
    exit 0
} catch { exit 45 }
