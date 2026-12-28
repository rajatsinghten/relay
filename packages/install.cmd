@echo off
setlocal
cd /d "%~dp0" || exit /b 1
echo Installing Relay and copying the offline OpenSSH package. Please wait...
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $src=Join-Path (Get-Location) 'relay.exe'; if ((Get-FileHash -LiteralPath $src).Hash -ne 'BINARYHASH') { throw 'Unexpected Relay checksum' }; $dir=Join-Path $env:LOCALAPPDATA 'Programs\Relay'; $dest=Join-Path $dir 'relay.exe'; New-Item -ItemType Directory -Force -Path $dir | Out-Null; if (Test-Path -LiteralPath $dest) { if ((Get-FileHash -LiteralPath $dest).Hash -ne 'BINARYHASH') { $backup=$dest+'.backup.'+[guid]::NewGuid(); Copy-Item -LiteralPath $dest -Destination $backup; Write-Host 'Previous version saved in' $backup; Copy-Item -LiteralPath $src -Destination $dest -Force } } else { Copy-Item -LiteralPath $src -Destination $dest }; $msi='OpenSSH-Win64-v10.4.0.0.msi'; Copy-Item -LiteralPath $msi -Destination (Join-Path $dir $msi) -Force; $old=[Environment]::GetEnvironmentVariable('Path','User'); if (($old -split ';') -notcontains $dir) { [Environment]::SetEnvironmentVariable('Path',((@($old,$dir) -ne '') -join ';'),'User') }; if ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected) { Write-Host 'Select Set up SSH in Relay.'; exit 0 }; & $dest setup; exit $LASTEXITCODE"
if errorlevel 1 (
 echo Installation or OpenSSH setup failed. See details above.
 pause
 exit /b 1
)
echo Open a fresh terminal and run relay.
pause
