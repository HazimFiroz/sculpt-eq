# Install a locally built release over the installed copy and reopen it (run from a normal terminal).
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\install-local.ps1 0.3.0
param([Parameter(Mandatory)][string]$Version)
$setup = Join-Path (Split-Path $PSScriptRoot) "release\$Version\Sculpt-EQ-Setup-$Version.exe"
if (-not (Test-Path $setup)) { "Not built: $setup"; exit 1 }
& $setup /S | Out-Null
Start-Sleep -Seconds 2
$k = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'Sculpt EQ*' }
"installed: $(($k | ForEach-Object { "$($_.DisplayName) $($_.DisplayVersion)" }) -join '; ')"
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Sculpt EQ.lnk'
$exe = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
if (-not (Get-Process | Where-Object { $_.Path -eq $exe })) { Start-Process $exe }
Start-Sleep -Seconds 5
$p = Get-Process | Where-Object { $_.Path -eq $exe -and $_.MainWindowTitle } | Select-Object -First 1
"running: $([bool]$p) ($exe)"
$apo = Join-Path $env:ProgramFiles 'EqualizerAPO\config\sculpt-eq.txt'
"Equalizer APO file (written $((Get-Item $apo).LastWriteTime.ToString('HH:mm:ss'))):"; Get-Content $apo -TotalCount 5
