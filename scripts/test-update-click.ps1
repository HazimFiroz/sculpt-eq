# Click the update button in the running installed app and wait for the update (see test-update.ps1).
$ErrorActionPreference = 'Continue'
$uninst = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$lnk = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Sculpt EQ.lnk'
$target = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath
if (-not (Get-Process | Where-Object { $_.Path -eq $target })) { Start-Process $target }; "3. using the running app at $target"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$ae = [System.Windows.Automation.AutomationElement]; $btn = $null
for ($i = 0; $i -lt 30 -and -not $btn; $i++) {
  Start-Sleep -Seconds 1
  $p = Get-Process | Where-Object { $_.Path -eq $target -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  if (-not $p) { continue }
  $win = $ae::FromHandle($p.MainWindowHandle)
  $cond = New-Object System.Windows.Automation.PropertyCondition($ae::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
  $btn = $win.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond) | Where-Object { $_.Current.Name -like '*Update * available*' } | Select-Object -First 1
}
if (-not $btn) { '   no update button appeared within 30 s'; exit 1 }
"   update button shown: '$($btn.Current.Name)'"
$clicked = Get-Date
$btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
"4. clicked it; waiting for the install and the restart..."
$done = $false
for ($i = 0; $i -lt 120 -and -not $done; $i++) {
  Start-Sleep -Seconds 1
  $ver = (Get-ItemProperty "$uninst\*" -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'Sculpt EQ*' }).DisplayVersion
  $p = Get-Process | Where-Object { $_.Path -eq $target -and $_.StartTime -gt $clicked } | Select-Object -First 1
  if ($ver -eq '0.2.91' -and $p) { $done = $true; "5. updated after $i s: installed version $ver, app reopened at $($p.StartTime.ToString('HH:mm:ss'))" }
}
if (-not $done) { "5. not finished after 120 s: installed version $ver, reopened: $([bool]$p)" }
$pre = Join-Path $env:APPDATA 'com.sculpt.eq\presets.json'
"6. presets after the update: $(((Get-Content $pre -Raw | ConvertFrom-Json).PSObject.Properties.Name) -join ', ')"
