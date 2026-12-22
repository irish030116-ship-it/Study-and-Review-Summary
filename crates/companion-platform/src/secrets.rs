use companion_core::secrets::SecretStore;

/// API 키를 보관할 저장소.
///
/// Windows에서는 자격 증명 관리자를 쓴다. 그 밖의 환경에서는 디스크에 남기지 않고
/// 앱이 켜져 있는 동안만 기억한다.
///
/// `profile`은 데이터 폴더를 따로 지정했을 때의 이름이다. 테스트용 폴더로 실행한 앱이
/// 평소에 쓰는 키를 덮어쓰지 않도록 저장 공간을 나눈다.
pub fn secret_store(profile: Option<&str>) -> Box<dyn SecretStore> {
    #[cfg(windows)]
    return Box::new(windows::CredentialManager::new(profile));
    #[cfg(not(windows))]
    {
        let _ = profile;
        Box::new(companion_core::secrets::InMemorySecretStore::default())
    }
}

#[cfg(windows)]
mod windows {
    use companion_core::error::{AppError, ErrorCode, Result};
    use companion_core::secrets::{Secret, SecretSlot, SecretStore};
    use keyring::Entry;

    pub struct CredentialManager {
        /// 자격 증명 관리자에 보이는 이름
        service: String,
    }

    impl CredentialManager {
        pub fn new(profile: Option<&str>) -> Self {
            Self {
                service: match profile {
                    Some(profile) => format!("Desk Companion ({profile})"),
                    None => "Desk Companion".to_owned(),
                },
            }
        }

        fn entry(&self, slot: SecretSlot) -> Result<Entry> {
            Entry::new(&self.service, slot.id()).map_err(|error| describe(&error))
        }
    }

    impl SecretStore for CredentialManager {
        fn get(&self, slot: SecretSlot) -> Result<Option<Secret>> {
            match self.entry(slot)?.get_password() {
                Ok(value) => Ok(Secret::new(&value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(describe(&error)),
            }
        }

        fn set(&self, slot: SecretSlot, secret: &Secret) -> Result<()> {
            self.entry(slot)?
                .set_password(secret.expose())
                .map_err(|error| describe(&error))
        }

        fn delete(&self, slot: SecretSlot) -> Result<()> {
            match self.entry(slot)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(describe(&error)),
            }
        }

        fn is_persistent(&self) -> bool {
            true
        }
    }

    /// 오류 값에 키가 담기는 경우가 있어서 종류만 남긴다.
    fn describe(error: &keyring::Error) -> AppError {
        let detail = match error {
            keyring::Error::PlatformFailure(_) => "platform failure",
            keyring::Error::NoStorageAccess(_) => "no storage access",
            keyring::Error::TooLong(..) => "too long",
            keyring::Error::BadEncoding(_) => "bad encoding",
            _ => "credential error",
        };
        AppError::new(ErrorCode::SecretStoreFailed, detail)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// 실제 자격 증명 관리자에 쓰고 지운다.
        #[test]
        fn round_trip_in_credential_manager() {
            let store = CredentialManager::new(Some("자동 테스트"));
            let secret = Secret::new("테스트용-값").unwrap();
            store.set(SecretSlot::Llm, &secret).unwrap();
            assert_eq!(store.get(SecretSlot::Llm).unwrap(), Some(secret));
            assert_eq!(store.get(SecretSlot::Tts).unwrap(), None);
            store.delete(SecretSlot::Llm).unwrap();
            assert_eq!(store.get(SecretSlot::Llm).unwrap(), None);
            store.delete(SecretSlot::Llm).unwrap();
        }
    }
}
