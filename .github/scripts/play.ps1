# WAV 파일을 기본 스피커로 재생한다. 가상 소리 장치에서는 이 소리가 마이크로 들어온다.
param([Parameter(Mandatory)][string]$File)
[System.Media.SoundPlayer]::new($File).PlaySync()
