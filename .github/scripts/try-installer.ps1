# 만든 설치 파일로 앱을 설치하고, 켜지는지 보고, 지워지는지 확인한다.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$setup = Get-ChildItem target/release/bundle/nsis/*.exe | Select-Object -First 1
'{0}: {1:N1}MB' -f $setup.Name, ($setup.Length / 1MB)
Start-Process $setup -ArgumentList '/S' -Wait

$folder = Join-Path $env:LOCALAPPDATA 'Desk Companion'
$app = Start-Process (Join-Path $folder 'desk-companion.exe') -PassThru
$data = Join-Path $env:LOCALAPPDATA 'app.deskcompanion.desktop'
for ($i = 0; $i -lt 60 -and -not $app.MainWindowHandle; $i++) {
  Start-Sleep -Milliseconds 500
  $app.Refresh()
  if ($app.HasExited) { throw "앱이 바로 꺼졌다. 종료 코드 $($app.ExitCode)" }
}
if (-not $app.MainWindowHandle) { throw '캐릭터 창이 뜨지 않았다.' }
"창이 떴다: $($app.MainWindowTitle), 메모리 $([int]($app.WorkingSet64 / 1MB))MB"
if (-not (Test-Path (Join-Path $data 'companion.db'))) { throw '데이터베이스가 없다.' }
Stop-Process $app
$app.WaitForExit()

Start-Process (Join-Path $folder 'uninstall.exe') -ArgumentList '/S' -Wait
Start-Sleep 3
if (Test-Path (Join-Path $folder 'desk-companion.exe')) { throw '지워지지 않았다.' }
if (-not (Test-Path (Join-Path $data 'companion.db'))) { throw '대화와 기억까지 지워졌다.' }
'설치하고, 켜고, 지웠다. 대화와 기억은 남아 있다.'
