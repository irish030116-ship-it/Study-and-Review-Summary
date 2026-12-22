//! 이 PC에서 돌아가는 Whisper 음성 인식.
//!
//! 앱 자신을 별도 프로세스로 한 번 더 실행해서 거기서 인식한다. 메모리가 모자라거나 오래된 CPU라서
//! 인식기가 강제 종료되어도 앱은 그대로 돌아가고, 인식이 끝나면 모델이 쓰던 메모리도 바로 돌려받는다.

use std::sync::Arc;

use companion_core::voice::stt::WhisperEngine;

pub fn whisper_engine() -> Arc<dyn WhisperEngine> {
    #[cfg(feature = "local-whisper")]
    return Arc::new(process::WhisperProcess);
    #[cfg(not(feature = "local-whisper"))]
    Arc::new(NotIncluded)
}

/// 인식용 프로세스로 실행됐으면 그 일을 하고 `true`를 돌려준다. `main`에서 가장 먼저 부른다.
pub fn run_as_whisper_worker() -> bool {
    #[cfg(feature = "local-whisper")]
    return worker::run_if_asked();
    #[cfg(not(feature = "local-whisper"))]
    false
}

#[cfg(feature = "local-whisper")]
const WORKER_ARGUMENT: &str = "--recognize-speech";

/// 로컬 음성 인식을 빼고 만든 앱
#[cfg(not(feature = "local-whisper"))]
struct NotIncluded;

#[cfg(not(feature = "local-whisper"))]
mod not_included {
    use std::path::Path;

    use companion_core::error::{ErrorCode, Result};
    use companion_core::voice::stt::{SttProvider, WhisperEngine};

    impl WhisperEngine for super::NotIncluded {
        fn check(&self) -> Result<()> {
            Err(ErrorCode::SttNotIncluded.into())
        }

        fn start(&self, _: &Path) -> Result<Box<dyn SttProvider>> {
            Err(ErrorCode::SttNotIncluded.into())
        }
    }
}

/// 앱 쪽: 인식용 프로세스를 띄우고 녹음을 넘긴다.
#[cfg(feature = "local-whisper")]
mod process {
    use std::path::Path;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use async_trait::async_trait;
    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::voice::Recording;
    use companion_core::voice::stt::{SttProvider, WhisperEngine};
    use tokio::io::AsyncWriteExt;
    use tokio::process::{Child, Command};

    /// 느린 PC에서 큰 모델을 쓰는 경우까지 기다리는 한도
    const LIMIT: Duration = Duration::from_secs(120);

    pub struct WhisperProcess;

    impl WhisperEngine for WhisperProcess {
        fn start(&self, model: &Path) -> Result<Box<dyn SttProvider>> {
            let unavailable = |error: std::io::Error| {
                AppError::new(ErrorCode::SttUnavailable, format!("spawn: {}", error.kind()))
            };
            let mut command = Command::new(std::env::current_exe().map_err(unavailable)?);
            command
                .arg(super::WORKER_ARGUMENT)
                .arg(model)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                // 도중에 취소하면 프로세스도 함께 끝난다.
                .kill_on_drop(true);
            #[cfg(windows)]
            command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
            let child = command.spawn().map_err(unavailable)?;
            Ok(Box::new(Worker { child: Some(child) }))
        }
    }

    struct Worker {
        child: Option<Child>,
    }

    #[async_trait]
    impl SttProvider for Worker {
        async fn transcribe(&mut self, audio: &Recording) -> Result<String> {
            let started = Instant::now();
            let failed = |detail: String| AppError::new(ErrorCode::SttFailed, detail);
            let mut child = self
                .child
                .take()
                .ok_or_else(|| failed("worker already used".into()))?;
            let mut stdin = child.stdin.take().ok_or_else(|| failed("no stdin".into()))?;
            let samples: Vec<u8> = audio
                .samples()
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect();

            let work = async {
                // 모델을 읽지 못해 먼저 끝난 경우에는 쓰기가 실패한다. 이유는 종료 코드로 알 수 있다.
                let _ = stdin.write_all(&samples).await;
                drop(stdin);
                child.wait_with_output().await
            };
            let output = tokio::time::timeout(LIMIT, work)
                .await
                .map_err(|_| failed("timeout".into()))?
                .map_err(|error| failed(format!("worker: {}", error.kind())))?;
            if !output.status.success() {
                return Err(failed(format!("worker {}", output.status)));
            }
            tracing::info!(
                audio_ms = audio.duration().as_millis() as u64,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "음성 인식 완료"
            );
            String::from_utf8(output.stdout).map_err(|_| failed("not utf-8".into()))
        }
    }
}

/// 인식용 프로세스 쪽: 모델을 읽고, 표준 입력으로 받은 녹음을 글로 바꿔 표준 출력으로 내보낸다.
#[cfg(feature = "local-whisper")]
mod worker {
    use std::ffi::OsString;
    use std::io::{self, Read, Write};
    use std::thread::available_parallelism;

    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError};

    pub fn run_if_asked() -> bool {
        let mut arguments = std::env::args_os().skip(1);
        if arguments
            .next()
            .is_none_or(|first| first != super::WORKER_ARGUMENT)
        {
            return false;
        }
        let Some(model) = arguments.next() else {
            std::process::exit(2);
        };
        // 인식기가 스스로 찍는 기록에는 들은 말이 섞일 수 있어서 모두 끈다.
        whisper_rs::install_logging_hooks();
        match serve(model) {
            Ok(()) => true,
            Err(_) => std::process::exit(1),
        }
    }

    fn serve(model: OsString) -> Result<(), Box<dyn std::error::Error>> {
        // 녹음하는 동안 모델을 읽어 두고 녹음이 끝나기를 기다린다.
        // whisper.cpp에 경로를 넘기면 Windows에서 컴파일러에 따라 한글 경로를 열지 못해서 직접 읽는다.
        let file = std::fs::read(model)?;
        let context =
            WhisperContext::new_from_buffer_with_params(&file, WhisperContextParameters::default())?;
        drop(file);
        let mut bytes = Vec::new();
        io::stdin().read_to_end(&mut bytes)?;
        let samples: Vec<f32> = bytes
            .as_chunks()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        if !samples.is_empty() {
            io::stdout().write_all(recognize(&context, &samples)?.as_bytes())?;
        }
        Ok(())
    }

    fn recognize(context: &WhisperContext, samples: &[f32]) -> Result<String, WhisperError> {
        let mut params = FullParams::new(SamplingStrategy::BeamSearch {
            beam_size: 5,
            patience: -1.0,
        });
        params.set_language(Some("ko"));
        params.set_n_threads(threads());
        params.set_no_context(true);
        params.set_no_timestamps(true);
        // 음악 기호나 괄호 같은 말이 아닌 표시를 내지 않게 한다.
        params.set_suppress_nst(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);

        let mut state = context.create_state()?;
        state.full(params, samples)?;
        Ok(state.as_iter().map(|segment| segment.to_string()).collect())
    }

    /// 화면과 다른 앱이 버벅이지 않게 두 개는 남겨 둔다.
    fn threads() -> i32 {
        let cores = available_parallelism().map_or(4, |count| count.get());
        cores.saturating_sub(2).clamp(2, 8) as i32
    }
}
