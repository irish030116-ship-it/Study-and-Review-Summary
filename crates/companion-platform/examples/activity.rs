//! 지금 앞에 있는 앱을 1초마다 출력한다. 앱 감지가 이 PC에서 잘 되는지 확인할 때 쓴다.
//!
//! ```sh
//! cargo run -p companion-platform --example activity        # 10초 동안
//! cargo run -p companion-platform --example activity -- 60  # 60초 동안
//! ```

use std::time::Duration;

fn main() {
    let seconds = std::env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(10_u32);
    let sensor = companion_platform::activity_sensor();
    for _ in 0..seconds {
        match sensor.sample() {
            Ok(sample) => println!(
                "{:?} | 입력 없이 {}초 | 방해 금지: {}",
                sample.foreground,
                sample.idle.as_secs(),
                sample.do_not_disturb
            ),
            Err(error) => println!("{error}"),
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
