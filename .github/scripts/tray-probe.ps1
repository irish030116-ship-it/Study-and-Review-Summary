# 잠깐 쓰는 점검. 알림 영역에 무엇이 있는지, 새로 넣은 아이콘이 나오는지 본다.
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
$icon = New-Object System.Windows.Forms.NotifyIcon
$icon.Icon = [System.Drawing.SystemIcons]::Information
$icon.Text = 'Tray probe'
$icon.Visible = $true
1..20 | ForEach-Object { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
$everything = [System.Windows.Automation.Condition]::TrueCondition
$desktop = [System.Windows.Automation.AutomationElement]::RootElement
foreach ($window in $desktop.FindAll('Children', $everything)) {
  $about = $window.Current
  "$($about.ClassName) | $($about.Name) | $($about.BoundingRectangle)"
  if ($about.ClassName -ne 'Shell_TrayWnd') { continue }
  foreach ($item in $window.FindAll('Descendants', $everything)) {
    $about = $item.Current
    "  $($about.ClassName) | $($about.AutomationId) | $($about.Name) | $($about.BoundingRectangle)"
  }
}
$icon.Dispose()
