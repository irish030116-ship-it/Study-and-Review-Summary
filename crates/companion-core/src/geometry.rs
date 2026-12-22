//! 화면 좌표.

/// 화면 위의 사각형. 배율을 곱한 실제 픽셀 단위이고, 주 모니터의 왼쪽이나 위에 있으면 좌표가 음수다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x.saturating_add_unsigned(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add_unsigned(self.height)
    }

    /// 점에서 가장 가까운 변까지의 거리. 안에 있으면 0이다.
    pub fn distance_to(&self, x: i32, y: i32) -> f64 {
        let gap = |value: i32, low: i32, high: i32| f64::from((low - value).max(value - high).max(0));
        gap(x, self.x, self.right()).hypot(gap(y, self.y, self.bottom()))
    }
}
