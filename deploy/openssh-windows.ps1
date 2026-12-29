# $archive and $server are supplied by Relay. Only this setup step runs elevated.
$ErrorActionPreference = 'Stop'
$stage = $null
$code = 43
$log = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Relay OpenSSH Setup.log'
function Write-Step([string]$message) {
    try {
        $line = [DateTime]::UtcNow.ToString('o') + ' ' + ($message -replace '[\r\n]', ' ')
        [IO.File]::AppendAllText($log, $line + [Environment]::NewLine)
    } catch { } # Logging must not interrupt setup.
}
try {
    if ((Test-Path $log) -and (Get-Item $log).Length -ge 1MB) {
        Move-Item -LiteralPath $log -Destination ($log + '.previous') -Force -ErrorAction SilentlyContinue
    }
    Write-Step "Checking existing Windows SSH components (server requested = $server)"
    $root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Relay OpenSSH 10.4'
    $client = Join-Path $root 'ssh.exe'
    $daemon = Join-Path $root 'sshd.exe'
    $service = Get-Service sshd -ErrorAction SilentlyContinue
    $needServer = $server -and !$service
    $needClient = !(Get-Command ssh.exe -CommandType Application -ErrorAction SilentlyContinue)
    if ($needServer -or $needClient) {
        # Extract the exact bytes checked here, never reopen a user-controlled path.
        Write-Step 'Reading embedded archive'
        $bytes = [IO.File]::ReadAllBytes($archive)
        $code = 44
        Write-Step 'Checking SHA-256'
        $sha = [Security.Cryptography.SHA256]::Create()
        $digest = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '')
        $sha.Dispose()
        if ($digest -ne 'b67ff8becd203502190ec42ac7787c24c2cd3325ed7700485fe7a1c83d2a7957') { throw 'Checksum mismatch' }
        $code = 45
        Write-Step 'Verified archive. Extracting OpenSSH'
        $stage = Join-Path (Split-Path $root) ('Relay-stage-' + [guid]::NewGuid())
        [void](New-Item -ItemType Directory -Path $stage)
        $zip = Join-Path $stage 'openssh.zip'
        [IO.File]::WriteAllBytes($zip, $bytes)
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($zip, $stage)
        $source = Join-Path $stage 'OpenSSH-Win64'
        if (!(Test-Path -LiteralPath $root)) {
            Write-Step 'Installing binaries into Program Files'
            [IO.Directory]::Move($source, $root)
        } else {
            Write-Step 'Checking existing OpenSSH files'
            # Client-only installations can later enable the server.
            $code = 46
            if ((Get-Item -LiteralPath $root).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Redirected installation' }
            foreach ($item in Get-ChildItem -LiteralPath $source -File) {
                $dest = Join-Path $root $item.Name
                if ((Get-FileHash -LiteralPath $dest).Hash -ne (Get-FileHash -LiteralPath $item.FullName).Hash) { throw 'Unexpected existing file' }
            }
        }
        if (!(Test-Path $client) -or !(Test-Path $daemon)) { throw 'Incomplete archive' }
    }
    if ($server) {
        $code = 47
        if ($needServer) {
            # The upstream install script deletes ssh-agent. Register only sshd.
            Write-Step 'Registering sshd with manual startup'
            New-Service -Name sshd -DisplayName 'OpenSSH SSH Server' -BinaryPathName ('"' + $daemon + '"') -StartupType Manual | Out-Null
            & "$env:SystemRoot\System32\sc.exe" privs sshd SeAssignPrimaryTokenPrivilege/SeTcbPrivilege/SeBackupPrivilege/SeRestorePrivilege/SeImpersonatePrivilege | Out-Null
            if ($LASTEXITCODE -ne 0) { throw 'Service configuration failed' }
        }
        $code = 48
        if ((Get-Service sshd).StartType -eq 'Disabled') { Set-Service sshd -StartupType Manual }
        Write-Step 'Starting sshd and waiting for Running'
        Start-Service sshd
        (Get-Service sshd).WaitForStatus('Running', [TimeSpan]::FromSeconds(20))
        if ($needServer) {
            $code = 49
            if (!(Get-NetFirewallRule -Name Relay-OpenSSH-LAN -ErrorAction SilentlyContinue)) {
                Write-Step 'Adding private local-subnet firewall rule'
                New-NetFirewallRule -Name Relay-OpenSSH-LAN -DisplayName 'Relay OpenSSH (private LAN)' -Direction Inbound -Protocol TCP -LocalPort 22 -Program $daemon -RemoteAddress LocalSubnet -Profile Private -Action Allow | Out-Null
            }
        }
    }
    $code = 0
} catch {
    Write-Step "Failure $code at line $($_.InvocationInfo.ScriptLineNumber) [$($_.FullyQualifiedErrorId)] $($_.Exception.Message)"
}
finally {
    Write-Step "Setup finished with code $code"
    if ($stage) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
exit $code
