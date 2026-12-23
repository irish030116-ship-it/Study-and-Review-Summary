# 실제 앱 테스트를 돌릴 컴퓨터를 살펴보고, 앱이 쓰는 WebView2에 맞는 Edge WebDriver와 마이크를 준비한다.
#
# CI 이미지에 들어 있는 드라이버는 Edge 브라우저에 맞춘 것이다. WebView2의 주 버전이 다르면 테스트를
# 시작하지 못하므로, 그때는 Microsoft가 배포하는 같은 버전의 드라이버를 내려받는다.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$os = Get-CimInstance Win32_OperatingSystem
"$($os.Caption) $($os.Version), $env:PROCESSOR_ARCHITECTURE"
# CI의 화면은 1024x768이라 배율을 높일 수 없다. 흔히 쓰는 크기로 키운다.
"화면: $('resolution 1920 1080' | & $env:E2E_DESKTOP_TOOL)"
# 마우스와 키보드로 조작하려면 다른 창이 위를 덮지 않아야 한다.
'clear' | & $env:E2E_DESKTOP_TOOL | ConvertFrom-Json
'describe' | & $env:E2E_DESKTOP_TOOL | ConvertFrom-Json

# WebView2의 버전이 적힌 곳: https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution
$client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$webview = 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software' |
  ForEach-Object { (Get-ItemProperty "$_\$client" -ErrorAction SilentlyContinue).pv } |
  Where-Object { $_ } |
  Select-Object -First 1
if (-not $webview) { throw 'WebView2가 설치되어 있지 않다.' }

$driver = Join-Path $env:EdgeWebDriver 'msedgedriver.exe'
$version = (Get-Item $driver).VersionInfo.ProductVersion
"WebView2 $webview, 이미지의 드라이버 $version"

if (([version]$version).Major -ne ([version]$webview).Major) {
  $kind = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'win64' }
  $folder = Join-Path $env:RUNNER_TEMP 'edge-driver'
  $url = "https://msedgedriver.microsoft.com/$webview/edgedriver_$kind.zip"
  Invoke-WebRequest $url -OutFile "$folder.zip"
  Expand-Archive "$folder.zip" $folder -Force
  $driver = Join-Path $folder 'msedgedriver.exe'
  "내려받은 드라이버를 쓴다: $url"
}
"NATIVE_DRIVER=$driver" >> $env:GITHUB_ENV

$sound = Get-CimInstance Win32_SoundDevice | Where-Object Status -eq 'OK'
if ($sound) {
  "소리 장치: $($sound.Name -join ', ')"
  $access = 'Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone'
  foreach ($key in "HKLM:\$access", "HKCU:\$access", "HKCU:\$access\NonPackaged") {
    "$key = $((Get-ItemProperty $key -ErrorAction SilentlyContinue).Value)"
  }
  Get-Service AudioSrv, AudioEndpointBuilder | ForEach-Object { "$($_.Name): $($_.Status)" }
  $model = Join-Path $env:RUNNER_TEMP 'for-tests-ggml-tiny.bin'
  $url = 'https://raw.githubusercontent.com/ggml-org/whisper.cpp/v1.8.3/models/for-tests-ggml-tiny.bin'
  Invoke-WebRequest $url -OutFile $model
  "E2E_WHISPER_MODEL=$model" >> $env:GITHUB_ENV
  'E2E_MIC_PLAYER=pwsh -NoProfile -File .github/scripts/play.ps1' >> $env:GITHUB_ENV
} else {
  '소리 장치가 없다. 마이크 테스트는 건너뛴다.'
}
