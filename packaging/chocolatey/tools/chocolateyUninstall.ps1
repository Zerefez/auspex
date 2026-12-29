$ErrorActionPreference = 'Stop'

$program = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'auspex.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Auspex.lnk'

# Auspex takes back what it changed. If that fails, this stops, and the package stays installed.
if (Test-Path $program) {
    Start-ChocolateyProcessAsAdmin -Statements '--uninstall' -ExeToRun $program | Out-Null
}
Remove-Item $shortcut -ErrorAction SilentlyContinue
