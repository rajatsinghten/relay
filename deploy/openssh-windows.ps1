# $archive and $server are supplied by Relay. Only this setup step runs elevated.
$ErrorActionPreference = 'Stop'
$stage = $null
$code = 43
try {
    $root = Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Relay OpenSSH 10.4'
    $client = Join-Path $root 'ssh.exe'
    $daemon = Join-Path $root 'sshd.exe'
    $service = Get-Service sshd -ErrorAction SilentlyContinue
    $needServer = $server -and !$service
    $needClient = !(Get-Command ssh.exe -CommandType Application -ErrorAction SilentlyContinue)
    if ($needServer -or $needClient) {
        # Extract the exact bytes checked here, never reopen a user-controlled path.
        $bytes = [IO.File]::ReadAllBytes($archive)
        $code = 44
        $sha = [Security.Cryptography.SHA256]::Create()
        $digest = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-', '')
        $sha.Dispose()
        if ($digest -ne 'b67ff8becd203502190ec42ac7787c24c2cd3325ed7700485fe7a1c83d2a7957') { throw 'Checksum mismatch' }
        $code = 45
        $stage = Join-Path (Split-Path $root) ('Relay-stage-' + [guid]::NewGuid())
        [void](New-Item -ItemType Directory -Path $stage)
        $zip = Join-Path $stage 'openssh.zip'
        [IO.File]::WriteAllBytes($zip, $bytes)
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($zip, $stage)
        $source = Join-Path $stage 'OpenSSH-Win64'
        if (!(Test-Path -LiteralPath $root)) {
            [IO.Directory]::Move($source, $root)
        } else {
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
            New-Service -Name sshd -DisplayName 'OpenSSH SSH Server' -BinaryPathName ('"' + $daemon + '"') -StartupType Manual | Out-Null
            & "$env:SystemRoot\System32\sc.exe" privs sshd SeAssignPrimaryTokenPrivilege/SeTcbPrivilege/SeBackupPrivilege/SeRestorePrivilege/SeImpersonatePrivilege | Out-Null
            if ($LASTEXITCODE -ne 0) { throw 'Service configuration failed' }
        }
        $code = 48
        if ((Get-Service sshd).StartType -eq 'Disabled') { Set-Service sshd -StartupType Manual }
        Start-Service sshd
        (Get-Service sshd).WaitForStatus('Running', [TimeSpan]::FromSeconds(20))
        if ($needServer) {
            $code = 49
            if (!(Get-NetFirewallRule -Name Relay-OpenSSH-LAN -ErrorAction SilentlyContinue)) {
                New-NetFirewallRule -Name Relay-OpenSSH-LAN -DisplayName 'Relay OpenSSH (private LAN)' -Direction Inbound -Protocol TCP -LocalPort 22 -Program $daemon -RemoteAddress LocalSubnet -Profile Private -Action Allow | Out-Null
            }
        }
    }
    $code = 0
} catch { Write-Error -ErrorAction Continue $_ }
finally {
    if ($stage) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
exit $code
