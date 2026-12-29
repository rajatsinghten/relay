$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Relay'
$dest = Join-Path $dir 'relay.exe'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
if (Test-Path -LiteralPath $dest) {
    Copy-Item -LiteralPath $dest -Destination ($dest + '.backup.' + [guid]::NewGuid())
}
$source = $env:RELAY_INSTALL_SOURCE
if ($source.StartsWith('\\?\UNC\')) { $source = '\\' + $source.Substring(8) }
elseif ($source.StartsWith('\\?\')) { $source = $source.Substring(4) }
Copy-Item -LiteralPath $source -Destination $dest -Force
$old = [Environment]::GetEnvironmentVariable('Path','User')
if (($old -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable('Path', ((@($old,$dir) -ne '') -join ';'), 'User')
}
