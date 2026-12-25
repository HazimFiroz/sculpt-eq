# Run by the 0.3 installer before it installs: removes Sculpt EQ 0.2.x (the Electron version), so the
# Start menu and desktop shortcuts open 0.3 and the two versions don't both write Equalizer APO's file.
# 0.2.x's saved data (%APPDATA%\sculpt-eq) is kept: 0.3 imports presets from it on first start.
$ErrorActionPreference = 'SilentlyContinue'
# electron-builder registers per-user installs under an ID derived from the app ID (com.sculpt.eq)
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\ebd81290-746c-58f5-892d-fb5ba4145cf2'
$k = Get-ItemProperty $key
if (-not $k) { 'Sculpt EQ 0.2.x is not installed'; exit 0 }
if ($k.UninstallString -notmatch '^"([^"]+)"') { 'Unexpected uninstall entry, leaving it alone'; exit 0 }
$uninst = $Matches[1]; $dir = Split-Path $uninst
# only ever act on the Electron version's own folder and uninstaller
if ((Split-Path $uninst -Leaf) -ne 'Uninstall Sculpt EQ.exe' -or (Split-Path $dir -Leaf) -ne 'Sculpt EQ') { "Unexpected uninstaller path $uninst, leaving it alone"; exit 0 }
if (-not (Test-Path $uninst)) { Remove-Item $key -Force; 'Removed a stale 0.2.x uninstall entry'; exit 0 }
"Removing Sculpt EQ $($k.DisplayVersion) from $dir"
# close it if it is running (only processes started from its folder)
Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($dir + '\', [StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force
Start-Sleep -Milliseconds 800
# _?= makes the uninstaller run in place and finish before returning (it must be the last argument)
Start-Process -FilePath $uninst -ArgumentList '/S', '/currentuser', "_?=$dir" -Wait
Remove-Item -LiteralPath $dir -Recurse -Force   # the uninstaller can't delete itself when run in place
if (Test-Path $key) { 'Warning: the 0.2.x uninstall entry is still there' } else { 'Sculpt EQ 0.2.x removed' }
