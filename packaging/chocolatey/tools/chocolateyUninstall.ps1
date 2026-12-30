$ErrorActionPreference = 'Stop'

$program = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'zervitor.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Zervitor.lnk'

# Zervitor takes back what it changed. If that fails, this stops, and the package stays installed.
if (Test-Path $program) {
    Start-ChocolateyProcessAsAdmin -Statements '--uninstall' -ExeToRun $program | Out-Null
}
Remove-Item $shortcut -ErrorAction SilentlyContinue
