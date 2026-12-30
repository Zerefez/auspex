# Windows can't replace a program that runs. It wakes everything that Zervitor has paused.
$program = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Definition) 'zervitor.exe'
Get-Process zervitor -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $program } | Stop-Process -Force
