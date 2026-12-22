//! 이 PC에서 쓰는 Whisper 모델 파일의 목록과 내려받기.

use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use futures_util::StreamExt;
use serde::Serialize;
use sha1::{Digest, Sha1};
use tokio_util::sync::CancellationToken;
use ts_rs::TS;

use crate::error::{AppError, ErrorCode, Result};
use crate::http::{HttpClients, describe};
use crate::sync::lock;

/// whisper.cpp 프로젝트가 공식으로 배포하는 위치
const SOURCE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
/// 이만큼 아무것도 받지 못하면 연결이 끊긴 것으로 본다.
const STALL_LIMIT: Duration = Duration::from_secs(30);

struct Spec {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    size_mb: u32,
    /// whisper.cpp의 `models/README.md`에 적힌 값
    sha1: &'static str,
}

const CATALOG: &[Spec] = &[
    Spec {
        id: "base",
        label: "가벼움 (base)",
        description: "빠르지만 한국어를 자주 잘못 알아들어요.",
        size_mb: 142,
        sha1: "465707469ff3a37a2b9b8d8f89f2f99de7299dac",
    },
    Spec {
        id: "small",
        label: "기본 (small)",
        description: "속도와 정확도의 균형이 좋아요.",
        size_mb: 466,
        sha1: "55356645c2b361a969dfd0ef2c5a50d530afd8d5",
    },
    Spec {
        id: "large-v3-turbo-q5_0",
        label: "정확함 (large-v3-turbo)",
        description: "가장 정확하지만 글로 바꾸는 데 훨씬 오래 걸려요.",
        size_mb: 547,
        sha1: "e050f7970618a659205450ad97eb95a18d69c9ee",
    },
];

/// 화면에 보여 줄 모델 하나.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WhisperModel {
    pub id: String,
    pub label: String,
    pub description: String,
    pub size_mb: u32,
    pub installed: bool,
    /// 내려받는 중이면 받은 비율(0~1)
    pub progress: Option<f32>,
}

pub struct WhisperModels {
    dir: PathBuf,
    http: HttpClients,
    source: String,
    catalog: &'static [Spec],
    download: Mutex<Option<Download>>,
}

struct Download {
    id: &'static str,
    progress: f32,
    cancel: CancellationToken,
}

impl WhisperModels {
    pub fn new(dir: PathBuf, http: HttpClients) -> Self {
        Self {
            dir,
            http,
            source: SOURCE.to_owned(),
            catalog: CATALOG,
            download: Mutex::new(None),
        }
    }

    pub fn list(&self) -> Vec<WhisperModel> {
        let download = lock(&self.download);
        self.catalog
            .iter()
            .map(|spec| WhisperModel {
                id: spec.id.into(),
                label: spec.label.into(),
                description: spec.description.into(),
                size_mb: spec.size_mb,
                installed: self.file(spec).is_file(),
                progress: download
                    .as_ref()
                    .filter(|download| download.id == spec.id)
                    .map(|download| download.progress),
            })
            .collect()
    }

    /// 내려받은 모델 파일의 위치
    pub fn installed(&self, id: &str) -> Result<PathBuf> {
        let file = self.file(self.spec(id)?);
        if file.is_file() {
            Ok(file)
        } else {
            Err(ErrorCode::SttModelMissing.into())
        }
    }

    /// 모델을 내려받고 손상되지 않았는지 확인한다. `on_change`는 진행률이 1%씩 바뀔 때마다 부른다.
    ///
    /// 도중에 취소하면 받던 파일을 지우고 `false`를 돌려준다.
    pub async fn download(&self, id: &str, on_change: impl Fn() + Send + Sync) -> Result<bool> {
        let spec = self.spec(id)?;
        let cancel = CancellationToken::new();
        {
            let mut download = lock(&self.download);
            if download.is_some() {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "another download is running",
                ));
            }
            *download = Some(Download {
                id: spec.id,
                progress: 0.0,
                cancel: cancel.clone(),
            });
        }
        on_change();
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => Ok(false),
            result = self.fetch(spec, &on_change) => result.map(|()| true),
        };
        if !matches!(result, Ok(true)) {
            let _ = fs::remove_file(self.partial(spec));
        }
        *lock(&self.download) = None;
        on_change();
        result
    }

    pub fn cancel_download(&self) {
        if let Some(download) = lock(&self.download).as_ref() {
            download.cancel.cancel();
        }
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        match fs::remove_file(self.file(self.spec(id)?)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(AppError::new(
                ErrorCode::StorageFailed,
                format!("remove model: {}", error.kind()),
            )),
            _ => Ok(()),
        }
    }

    async fn fetch(&self, spec: &'static Spec, on_change: &(impl Fn() + Send + Sync)) -> Result<()> {
        let failed = |detail: String| AppError::new(ErrorCode::ModelDownloadFailed, detail);
        let on_disk = |error: std::io::Error| failed(format!("write: {}", error.kind()));

        let response = self
            .http
            .internet()
            .get(format!("{}/ggml-{}.bin", self.source, spec.id))
            .send()
            .await
            .map_err(|error| failed(describe(&error).into()))?;
        if !response.status().is_success() {
            return Err(failed(format!("http {}", response.status().as_u16())));
        }
        let total = response
            .content_length()
            .unwrap_or(u64::from(spec.size_mb) * 1024 * 1024)
            .max(1);

        fs::create_dir_all(&self.dir).map_err(on_disk)?;
        let partial = self.partial(spec);
        let mut file = File::create(&partial).map_err(on_disk)?;
        let mut hash = Sha1::new();
        let mut received = 0u64;
        let mut body = response.bytes_stream();
        loop {
            let chunk = match tokio::time::timeout(STALL_LIMIT, body.next()).await {
                Ok(Some(chunk)) => chunk.map_err(|error| failed(describe(&error).into()))?,
                Ok(None) => break,
                Err(_) => return Err(failed("stalled".into())),
            };
            file.write_all(&chunk).map_err(on_disk)?;
            hash.update(&chunk);
            received += chunk.len() as u64;
            if self.note_progress((received as f64 / total as f64).min(1.0) as f32) {
                on_change();
            }
        }
        file.sync_all().map_err(on_disk)?;
        drop(file);

        let digest: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
        if digest != spec.sha1 {
            return Err(AppError::new(
                ErrorCode::ModelChecksumMismatch,
                format!("{} ({received} bytes)", spec.id),
            ));
        }
        fs::rename(&partial, self.file(spec)).map_err(on_disk)?;
        tracing::info!(
            model = spec.id,
            bytes = received,
            "음성 인식 모델을 내려받았습니다"
        );
        Ok(())
    }

    /// 화면에 알릴 만큼 진행됐으면 `true`
    fn note_progress(&self, progress: f32) -> bool {
        let mut download = lock(&self.download);
        let Some(download) = download.as_mut() else {
            return false;
        };
        if progress - download.progress < 0.01 {
            return false;
        }
        download.progress = progress;
        true
    }

    fn spec(&self, id: &str) -> Result<&'static Spec> {
        self.catalog
            .iter()
            .find(|spec| spec.id == id)
            .ok_or_else(|| ErrorCode::SttModelMissing.into())
    }

    fn file(&self, spec: &Spec) -> PathBuf {
        self.dir.join(format!("ggml-{}.bin", spec.id))
    }

    fn partial(&self, spec: &Spec) -> PathBuf {
        self.dir.join(format!("ggml-{}.bin.part", spec.id))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use tempfile::TempDir;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    const TEST_CATALOG: &[Spec] = &[Spec {
        id: "tiny",
        label: "시험용",
        description: "",
        size_mb: 1,
        // "whisper model"의 SHA-1
        sha1: "674e13baecf47fd22f9516a0ec9ef625e60981ec",
    }];

    async fn models(response: ResponseTemplate) -> (WhisperModels, TempDir, MockServer) {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/ggml-tiny.bin"))
            .respond_with(response)
            .mount(&server)
            .await;
        let dir = TempDir::new().unwrap();
        let mut models = WhisperModels::new(dir.path().join("models"), HttpClients::new().unwrap());
        models.source = server.uri();
        models.catalog = TEST_CATALOG;
        (models, dir, server)
    }

    fn files(dir: &TempDir) -> Vec<String> {
        fs::read_dir(dir.path().join("models"))
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default()
    }

    #[tokio::test]
    async fn downloads_and_removes() {
        let (models, dir, _server) =
            models(ResponseTemplate::new(200).set_body_string("whisper model")).await;
        assert_eq!(
            models.installed("tiny").unwrap_err().code,
            ErrorCode::SttModelMissing
        );
        let changes = AtomicU32::new(0);
        let done = models.download("tiny", || {
            changes.fetch_add(1, Ordering::Relaxed);
        });
        assert!(done.await.unwrap());
        assert!(changes.load(Ordering::Relaxed) >= 3);
        assert_eq!(files(&dir), ["ggml-tiny.bin"]);
        assert!(models.list()[0].installed && models.list()[0].progress.is_none());
        assert!(models.installed("tiny").is_ok());
        models.remove("tiny").unwrap();
        models.remove("tiny").unwrap();
        assert!(!models.list()[0].installed);
    }

    #[tokio::test]
    async fn rejects_damaged_files_and_errors() {
        let (models, dir, _server) = models(ResponseTemplate::new(200).set_body_string("broken")).await;
        let error = models.download("tiny", || {}).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelChecksumMismatch);
        assert!(files(&dir).is_empty());
        assert_eq!(
            models.download("../x", || {}).await.unwrap_err().code,
            ErrorCode::SttModelMissing
        );

        let (models, dir, _server) = self::models(ResponseTemplate::new(404)).await;
        let error = models.download("tiny", || {}).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelDownloadFailed);
        assert!(files(&dir).is_empty());
    }

    #[tokio::test]
    async fn can_be_cancelled() {
        let slow = ResponseTemplate::new(200)
            .set_body_string("whisper model")
            .set_delay(Duration::from_secs(20));
        let (models, dir, _server) = models(slow).await;
        let models = Arc::new(models);
        let task = tokio::spawn({
            let models = models.clone();
            async move { models.download("tiny", || {}).await }
        });
        while models.list()[0].progress.is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(
            models.download("tiny", || {}).await.unwrap_err().code,
            ErrorCode::InvalidInput
        );
        models.cancel_download();
        assert!(!task.await.unwrap().unwrap());
        assert!(files(&dir).is_empty());
    }
}
