# Read-only check of a running Sculpt EQ 0.3 (run it from a normal terminal, not from inside another app's sandbox).
Start-Sleep -Seconds 4
$d = Join-Path $env:APPDATA 'com.sculpt.eq'
'--- process'
Get-Process sculpt-eq -ErrorAction SilentlyContinue | Select-Object Id, MainWindowTitle, Responding | Format-Table -AutoSize
"--- data folder: $d"
Get-ChildItem $d -ErrorAction SilentlyContinue | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
'--- import from 0.2.x'
Get-Content (Join-Path $d 'imported-from-0.2.txt') -ErrorAction SilentlyContinue
'--- Equalizer APO file'
Get-Content (Join-Path $env:ProgramFiles 'EqualizerAPO\config\sculpt-eq.txt') -TotalCount 6
