//! 잠금 보조 함수.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// 다른 작업이 패닉해서 잠금이 오염되어도 앱 전체가 멈추지 않도록 값을 그대로 꺼내 쓴다.
pub fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
