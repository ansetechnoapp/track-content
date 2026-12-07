param(
    [Parameter(Mandatory = $true)][string]$ShortcutPath,
    [Parameter(Mandatory = $true)][string]$TargetPath,
    [Parameter(Mandatory = $true)][string]$WorkingDirectory
)

$ErrorActionPreference = 'Stop'
if (-not [System.IO.Path]::IsPathRooted($ShortcutPath) -or
    -not [System.IO.Path]::IsPathRooted($TargetPath) -or
    -not [System.IO.Path]::IsPathRooted($WorkingDirectory)) {
    throw 'Les chemins du raccourci, du binaire et du dossier de travail doivent etre absolus.'
}
if (-not (Test-Path -LiteralPath $ShortcutPath -PathType Leaf)) {
    throw "Raccourci Track Content introuvable : $ShortcutPath"
}
if (-not (Test-Path -LiteralPath $TargetPath -PathType Leaf)) {
    throw "Binaire Desktop a activer introuvable : $TargetPath"
}

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($ShortcutPath)
$shortcut.TargetPath = (Resolve-Path -LiteralPath $TargetPath).Path
$shortcut.Arguments = ''
$shortcut.WorkingDirectory = (Resolve-Path -LiteralPath $WorkingDirectory).Path
$shortcut.Description = 'Track Content Desktop'
$shortcut.Save()

$verified = $shell.CreateShortcut($ShortcutPath)
if ([System.IO.Path]::GetFullPath($verified.TargetPath) -ne [System.IO.Path]::GetFullPath($TargetPath) -or
    [System.IO.Path]::GetFullPath($verified.WorkingDirectory) -ne [System.IO.Path]::GetFullPath($WorkingDirectory)) {
    throw 'Le raccourci ne reference pas le bundle Desktop publie.'
}
