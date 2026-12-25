# Close-to-tray test for a Sculpt EQ build. Run from a normal terminal (not inside another app's sandbox).
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File scripts\test-close.ps1 <path to sculpt-eq.exe>
param([Parameter(Mandatory)][string]$Exe)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr p);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
}
'@
function Find-Main([int]$procId) { # the top-level window titled "Sculpt EQ" belonging to the process
  $script:found = [IntPtr]::Zero
  [W]::EnumWindows({ param($h, $p) $o = 0; [void][W]::GetWindowThreadProcessId($h, [ref]$o); if ($o -eq $procId) { $sb = New-Object System.Text.StringBuilder 64; [void][W]::GetWindowText($h, $sb, 64); if ($sb.ToString() -eq 'Sculpt EQ') { $script:found = $h; return $false } }; return $true }, [IntPtr]::Zero) | Out-Null
  $script:found
}
$apo = Join-Path $env:ProgramFiles 'EqualizerAPO\config\sculpt-eq.txt'
$hash = { (Get-FileHash $apo -Algorithm SHA256).Hash.Substring(0, 12) }
if (Get-Process sculpt-eq -ErrorAction SilentlyContinue) { 'Sculpt EQ is already running: quit it first'; exit 1 }
"1. Equalizer APO file before launch: $(& $hash)"
$p = Start-Process $Exe -PassThru; Start-Sleep -Seconds 6
$h = Find-Main $p.Id
"2. launched: pid $($p.Id), window visible: $([W]::IsWindowVisible($h))"
"   Equalizer APO file after launch (rewritten with the same session): $(& $hash)"
$before = & $hash
[void][W]::PostMessage($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)   # WM_CLOSE: what the X button, Alt+F4 and the taskbar send
Start-Sleep -Seconds 2
$alive = -not $p.HasExited
"3. after closing the window: still running: $alive, window visible: $([W]::IsWindowVisible($h))"
"   Equalizer APO file unchanged by closing: $((& $hash) -eq $before)"
Start-Process $Exe; Start-Sleep -Seconds 2   # a second launch should bring the hidden window back (single instance)
"4. after launching again: window visible: $([W]::IsWindowVisible($h)), Sculpt EQ processes: $(@(Get-Process sculpt-eq).Count) (should be 1)"
