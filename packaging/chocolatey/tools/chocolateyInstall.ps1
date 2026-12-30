$ErrorActionPreference = 'Stop'

$tools = Split-Path -Parent $MyInvocation.MyCommand.Definition
$program = Join-Path $tools 'zervitor.exe'

$download = @{
    PackageName    = $env:ChocolateyPackageName
    FileFullPath   = $program
    Url            = '@ADDRESS@/zervitor-x86.exe'
    Checksum       = '@X86@'
    ChecksumType   = 'sha256'
    Url64bit       = '@ADDRESS@/zervitor.exe'
    Checksum64     = '@X64@'
    ChecksumType64 = 'sha256'
}

# Windows on ARM counts as 64-bit too, but has a version of its own.
$windows = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
if ($windows.PROCESSOR_ARCHITECTURE -eq 'ARM64') {
    $download.Url64bit = '@ADDRESS@/zervitor-arm64.exe'
    $download.Checksum64 = '@ARM64@'
}

Get-ChocolateyWebFile @download

# Zervitor has a window, so a terminal should not wait until it ends.
New-Item "$program.gui" -ItemType File -Force | Out-Null

$shortcut = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Zervitor.lnk'
Install-ChocolateyShortcut -ShortcutFilePath $shortcut -TargetPath $program
