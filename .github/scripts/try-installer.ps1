# 만든 설치 파일로 앱을 설치하고, 켜지는지 보고, 지워지는지 확인한다.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

# 앱은 안 보이는 보조 창도 만들어서, 프로세스의 "주 창"만으로는 캐릭터 창이 떴는지 알 수 없다.
Add-Type -Namespace Native -Name User32 -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindow(string type, string title);
[DllImport("user32.dll")]
public static extern bool IsWindowVisible(IntPtr window);
'@
function Test-Character {
  [Native.User32]::IsWindowVisible([Native.User32]::FindWindow([NullString]::Value, 'Desk Companion'))
}

$setup = Get-ChildItem target/release/bundle/nsis/*.exe | Select-Object -First 1
'{0}: {1:N1}MB' -f $setup.Name, ($setup.Length / 1MB)
Start-Process $setup -ArgumentList '/S' -Wait

$folder = Join-Path $env:LOCALAPPDATA 'Desk Companion'
$database = Join-Path $env:LOCALAPPDATA 'app.deskcompanion.desktop/companion.db'
$started = Get-Date
$app = Start-Process (Join-Path $folder 'desk-companion.exe') -PassThru
while (-not (Test-Character)) {
  if ($app.HasExited) { throw "앱이 바로 꺼졌다. 종료 코드 $($app.ExitCode)" }
  if ((Get-Date) - $started -gt '00:01:00') { throw '캐릭터 창이 뜨지 않았다.' }
  Start-Sleep -Milliseconds 100
}
'캐릭터 창이 {0:N1}초 만에 떴다.' -f ((Get-Date) - $started).TotalSeconds
if (-not (Test-Path $database)) { throw '데이터베이스가 없다.' }
Start-Sleep 5
if ($app.HasExited -or -not (Test-Character)) { throw '뜬 다음에 꺼졌다.' }
Stop-Process $app
$app.WaitForExit()

Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
Start-Sleep 3
if (Test-Path (Join-Path $folder 'desk-companion.exe')) { throw '지워지지 않았다.' }
if (-not (Test-Path $database)) { throw '대화와 기억까지 지워졌다.' }
'설치하고, 켜고, 지웠다. 대화와 기억은 남아 있다.'
