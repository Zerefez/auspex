# Windows can't replace a program that runs. It wakes everything that Auspex has paused.
$program = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'auspex.exe'
Get-Process auspex -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program } | Stop-Process -Force
