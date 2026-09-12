param(
  [ValidateSet('list', 'capture', 'focus', 'click', 'click-background', 'keys', 'close')][string]$Action = 'list',
  [long]$WindowHandle = 0,
  [int]$X = 0,
  [int]$Y = 0,
  [string]$Keys = '',
  [switch]$IncludeHidden,
  [string]$OutputPath = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class CapcutExportUi {
  public delegate bool EnumProc(IntPtr handle, IntPtr param);
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr param);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr handle);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr handle, out uint processId);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr handle, StringBuilder text, int max);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr handle, StringBuilder text, int max);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr handle, out Rect rect);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr handle);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr handle, int command);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr handle, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr handle, uint message, IntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][CapcutExportUi]::SetProcessDPIAware()
$capcutProcessIds = @(Get-Process -Name CapCut -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Id)
$capcutWindows = [Collections.Generic.List[object]]::new()
[void][CapcutExportUi]::EnumWindows({ param($handle, $unused)
  [uint32]$windowProcessId = 0
  [void][CapcutExportUi]::GetWindowThreadProcessId($handle, [ref]$windowProcessId)
  if ($windowProcessId -in $capcutProcessIds -and ($IncludeHidden -or [CapcutExportUi]::IsWindowVisible($handle))) {
    $title = [Text.StringBuilder]::new(1024)
    $className = [Text.StringBuilder]::new(256)
    $bounds = [CapcutExportUi+Rect]::new()
    [void][CapcutExportUi]::GetWindowText($handle, $title, 1024)
    [void][CapcutExportUi]::GetClassName($handle, $className, 256)
    [void][CapcutExportUi]::GetWindowRect($handle, [ref]$bounds)
    $capcutWindows.Add([pscustomobject]@{ Handle=$handle.ToInt64(); ProcessId=$windowProcessId; Title=$title.ToString(); Class=$className.ToString(); Left=$bounds.Left; Top=$bounds.Top; Width=$bounds.Right-$bounds.Left; Height=$bounds.Bottom-$bounds.Top })
  }
  return $true
}, [IntPtr]::Zero)
if ($Action -eq 'list') { $capcutWindows | ConvertTo-Json; exit }
$targetWindow = $capcutWindows | Where-Object Handle -eq $WindowHandle | Select-Object -First 1
if (!$targetWindow) { throw 'The requested visible CapCut window no longer exists.' }
$targetHandle = [IntPtr]$WindowHandle
if ($Action -eq 'capture') {
  if (!$OutputPath) { throw 'An output path is required.' }
  $bitmap = [Drawing.Bitmap]::new($targetWindow.Width, $targetWindow.Height)
  $graphics = [Drawing.Graphics]::FromImage($bitmap)
  $dc = $graphics.GetHdc()
  try { $captured = [CapcutExportUi]::PrintWindow($targetHandle, $dc, 2) } finally { $graphics.ReleaseHdc($dc) }
  try {
    if (!$captured) { throw 'CapCut window capture failed.' }
    $bitmap.Save([IO.Path]::GetFullPath($OutputPath), [Drawing.Imaging.ImageFormat]::Png)
  } finally { $graphics.Dispose(); $bitmap.Dispose() }
  Write-Output ([IO.Path]::GetFullPath($OutputPath))
  exit
}
if ($Action -eq 'click-background') {
  if ($X -lt 0 -or $Y -lt 0 -or $X -ge $targetWindow.Width -or $Y -ge $targetWindow.Height) { throw 'Click is outside the CapCut window.' }
  $coordinates = [IntPtr](($Y -shl 16) -bor ($X -band 0xffff))
  [void][CapcutExportUi]::PostMessage($targetHandle, 0x200, [IntPtr]::Zero, $coordinates)
  [void][CapcutExportUi]::PostMessage($targetHandle, 0x201, [IntPtr]1, $coordinates)
  [void][CapcutExportUi]::PostMessage($targetHandle, 0x202, [IntPtr]::Zero, $coordinates)
  Write-Output "Targeted click sent to CapCut window $WindowHandle"
  exit
}
[void][CapcutExportUi]::ShowWindow($targetHandle, 9)
[void][CapcutExportUi]::SetForegroundWindow($targetHandle)
Start-Sleep -Milliseconds 200
if ([CapcutExportUi]::GetForegroundWindow() -ne $targetHandle) { throw 'CapCut did not take focus; no input sent.' }
switch ($Action) {
  'keys' { [Windows.Forms.SendKeys]::SendWait($Keys) }
  'click' {
    $currentBounds = [CapcutExportUi+Rect]::new()
    [void][CapcutExportUi]::GetWindowRect($targetHandle, [ref]$currentBounds)
    if ($X -lt 0 -or $Y -lt 0 -or $X -ge ($currentBounds.Right-$currentBounds.Left) -or $Y -ge ($currentBounds.Bottom-$currentBounds.Top)) { throw 'Click is outside the CapCut window.' }
    [void][CapcutExportUi]::SetCursorPos($currentBounds.Left+$X, $currentBounds.Top+$Y)
    [CapcutExportUi]::mouse_event(2,0,0,0,[UIntPtr]::Zero)
    [CapcutExportUi]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
  }
  'close' { [void][CapcutExportUi]::PostMessage($targetHandle, 0x10, [IntPtr]::Zero, [IntPtr]::Zero) }
}
Write-Output "$Action sent to CapCut window $WindowHandle"
