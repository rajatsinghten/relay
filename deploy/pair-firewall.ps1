$ErrorActionPreference = 'Stop'
try {
    if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { exit 51 }
    $name = 'Relay-Pair-47821'
    $rule = Get-NetFirewallRule -Name $name -ErrorAction SilentlyContinue
    if ($rule) { $rule | Remove-NetFirewallRule }
    New-NetFirewallRule -Name $name -DisplayName 'Relay paired devices (local subnet)' -Direction Inbound -Enabled True -Action Allow -Profile Any -Program $exe -Protocol TCP -LocalPort 47821 -RemoteAddress LocalSubnet | Out-Null
    exit 0
} catch { exit 52 }
