# Liste les boîtes de dialogue du logiciel, ou clique un bouton de l'une d'elles.
# Limité aux fenêtres du processus indiqué et de ses enfants.
param([Parameter(Mandatory)][int]$RootProcessId, [long]$Hwnd = 0, [string]$Button = '', [string]$Text = '')
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class TcWindows {
  delegate bool Each(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, Each e, IntPtr p);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, StringBuilder l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public class Control { public long Hwnd; public string Class; public string Text; public bool Enabled; }
  // Boîtes Windows classiques : leurs boutons échappent parfois à UI Automation.
  public static List<Control> Controls(long dialog) {
    var found = new List<Control>();
    EnumChildWindows(new IntPtr(dialog), (h, p) => {
      if (!IsWindowVisible(h)) return true;
      var name = new StringBuilder(256); GetClassName(h, name, 256);
      if (name.ToString() != "Button" && name.ToString() != "Edit") return true;
      var text = new StringBuilder(1024); IntPtr ignored; SendMessageTimeout(h, 0x000D, new IntPtr(1024), text, 2, 500, out ignored);
      found.Add(new Control { Hwnd = h.ToInt64(), Class = name.ToString(), Text = text.ToString().Replace("&", ""), Enabled = IsWindowEnabled(h) });
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static void SetText(long h, string text) { IntPtr ignored; SendMessageTimeout(new IntPtr(h), 0x000C, IntPtr.Zero, text, 2, 2000, out ignored); }
  public static void Click(long h) { PostMessage(new IntPtr(h), 0x00F5, IntPtr.Zero, IntPtr.Zero); }
  public class Info { public long Hwnd; public uint Pid; public string Title; public string Class; public bool Owned; }
  public static List<Info> All() {
    var found = new List<Info>();
    EnumWindows((h, p) => {
      if (!IsWindowVisible(h)) return true;
      uint pid; GetWindowThreadProcessId(h, out pid);
      var title = new StringBuilder(512); GetWindowText(h, title, 512);
      var name = new StringBuilder(256); GetClassName(h, name, 256);
      found.Add(new Info { Hwnd = h.ToInt64(), Pid = pid, Title = title.ToString(), Class = name.ToString(), Owned = GetWindow(h, 4) != IntPtr.Zero });
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
'@
function Write-Result($value) { $value | ConvertTo-Json -Depth 5 -Compress; exit 0 }

$parents = @{}
Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId | ForEach-Object { $parents[[int]$_.ProcessId] = [int]$_.ParentProcessId }
$family = @{ $RootProcessId = $true }
do {
  $before = $family.Count
  foreach ($id in $parents.Keys) { if ($family.ContainsKey($parents[$id])) { $family[$id] = $true } }
} while ($family.Count -gt $before)

$element = [System.Windows.Automation.AutomationElement]
function Find-Controls($root, $type) {
  $condition = [System.Windows.Automation.PropertyCondition]::new($element::ControlTypeProperty, $type)
  @($root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition))
}
$buttonType = [System.Windows.Automation.ControlType]::Button
$editType = [System.Windows.Automation.ControlType]::Edit
$dialogs = @([TcWindows]::All() | Where-Object { $family.ContainsKey([int]$_.Pid) -and ($_.Owned -or $_.Class -eq '#32770') -and $_.Title })

if (-not $Hwnd) {
  Write-Result @{ schema_version = 1; dialogs = @($dialogs | ForEach-Object {
    if ($_.Class -eq '#32770') {
      $controls = [TcWindows]::Controls($_.Hwnd)
      return @{ hwnd = $_.Hwnd; title = $_.Title; class = $_.Class
        buttons = @($controls | Where-Object { $_.Class -eq 'Button' -and $_.Text } | ForEach-Object { $_.Text })
        fields = @($controls | Where-Object { $_.Class -eq 'Edit' } | ForEach-Object { $_.Text }) }
    }
    $root = $element::FromHandle([IntPtr]$_.Hwnd)
    @{ hwnd = $_.Hwnd; title = $_.Title; class = $_.Class
       buttons = @(Find-Controls $root $buttonType | ForEach-Object { $_.Current.Name } | Where-Object { $_ } | Select-Object -First 40)
       fields = @(Find-Controls $root $editType | ForEach-Object { $_.Current.Name } | Select-Object -First 20) }
  }) }
}

$dialog = $dialogs | Where-Object { $_.Hwnd -eq $Hwnd } | Select-Object -First 1
if (-not $dialog) { Write-Result @{ error = "La boîte $Hwnd n'appartient pas au logiciel ou n'est plus ouverte." } }
function Write-Clicked {
  Start-Sleep -Milliseconds 700
  $open = [bool]([TcWindows]::All() | Where-Object { $_.Hwnd -eq $Hwnd })
  Write-Result @{ schema_version = 1; clicked = $Button; dialog = $dialog.Title; still_open = $open }
}
if ($dialog.Class -eq '#32770') {
  $controls = [TcWindows]::Controls($Hwnd)
  $target = $controls | Where-Object { $_.Class -eq 'Button' -and $_.Text -eq $Button -and $_.Enabled } | Select-Object -First 1
  if (-not $target) { Write-Result @{ error = "Bouton « $Button » introuvable ou grisé. Boutons présents : $(($controls | Where-Object { $_.Class -eq 'Button' -and $_.Text } | ForEach-Object { $_.Text }) -join ' | ')" } }
  if ($Text) {
    $field = $controls | Where-Object { $_.Class -eq 'Edit' } | Select-Object -First 1
    if (-not $field) { Write-Result @{ error = 'Cette boîte ne contient aucun champ de texte.' } }
    [TcWindows]::SetText($field.Hwnd, $Text)
  }
  [TcWindows]::Click($target.Hwnd)
  Write-Clicked
}

$root = $element::FromHandle([IntPtr]$Hwnd)
if ($Text) {
  $field = Find-Controls $root $editType | Select-Object -First 1
  if (-not $field) { Write-Result @{ error = 'Cette boîte ne contient aucun champ de texte.' } }
  $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($Text)
}
$names = @()
for ($turn = 0; $turn -lt 10; $turn++) {
  $all = Find-Controls $root $buttonType
  $names = @($all | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
  $target = $all | Where-Object { $_.Current.Name -eq $Button -and $_.Current.IsEnabled } | Select-Object -First 1
  if ($target) {
    # Chromium ignore les clics pendant la première demi-seconde d'une boîte.
    Start-Sleep -Milliseconds 900
    $target.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Write-Clicked
  }
  Start-Sleep -Milliseconds 300
}
Write-Result @{ error = "Bouton « $Button » introuvable ou grisé. Boutons présents : $($names -join ' | ')" }
