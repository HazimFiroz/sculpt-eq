# Read-only: lists the preset names in every saved copy (run from a normal terminal to see the real AppData).
$d = Join-Path $env:APPDATA 'com.sculpt.eq'
"Data folder: $d"
$files = @(Get-Item (Join-Path $d 'presets.json'), (Join-Path $d 'presets.json.bak') -ErrorAction SilentlyContinue) + @(Get-ChildItem (Join-Path $d 'backups') -Filter 'presets-*.json' -ErrorAction SilentlyContinue)
foreach ($f in $files) {
  $names = try { (Get-Content $f.FullName -Raw | ConvertFrom-Json).PSObject.Properties.Name -join ', ' } catch { '(unreadable)' }
  '{0,-28} {1,6} bytes  {2:HH:mm:ss}  {3}' -f $f.Name, $f.Length, $f.LastWriteTime, $names
}
$st = Get-Content (Join-Path $d 'state.json') -Raw -ErrorAction SilentlyContinue | ConvertFrom-Json
"state.json: current preset '$($st.preset)', $(@($st.L).Count) bands, written $((Get-Item (Join-Path $d 'state.json')).LastWriteTime.ToString('HH:mm:ss'))"
$priv = Join-Path $env:LOCALAPPDATA 'Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\com.sculpt.eq'
"Private copy inside Claude's container exists: $(Test-Path $priv)"
