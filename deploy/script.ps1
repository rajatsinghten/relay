$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding($false, $true)
[Console]::OutputEncoding = $utf8
try {
    $parameters = @($utf8.GetString([Convert]::FromBase64String($env:RELAY_PS_ARGS)) | ConvertFrom-Json | ForEach-Object { $_ })
    $global:LASTEXITCODE = 0
    if ($env:RELAY_PS_FILE) {
        & $env:RELAY_PS_FILE @parameters
    } else {
        $reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), $utf8, $true)
        $source = $reader.ReadToEnd()
        $block = [ScriptBlock]::Create($source)
        & $block @parameters
    }
    if (!$? -and !$LASTEXITCODE) { exit 1 }
    exit $LASTEXITCODE
} catch [System.Management.Automation.PSSecurityException] {
    [Console]::Error.WriteLine("EXECUTION_POLICY: Windows blocked the script. Check Get-ExecutionPolicy -List and use an approved signed script.")
    exit 1
} catch {
    [Console]::Error.WriteLine($_.Exception.Message)
    exit 1
}
