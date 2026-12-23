//! 캐릭터 창을 어디에 얼마나 크게 놓을지 정한다.
//!
//! 창 안에는 아래에서부터 입력칸, 캐릭터, 말풍선이 차례로 놓인다. 창의 아래쪽 가운데를 기준점으로
//! 삼기 때문에 크기를 바꿔도 캐릭터가 제자리에 서 있다. 여기 있는 길이는 `companion.css`와 같아야 한다.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::geometry::Rect;

/// 배율이 1일 때 캐릭터의 가로와 세로(논리 픽셀)
const CHARACTER: f64 = 240.0;
const INPUT_HEIGHT: f64 = 58.0;
const BUBBLE_HEIGHT: f64 = 302.0;
/// 말풍선에 글이 들어갈 수 있는 최소 너비
const MIN_WIDTH: f64 = 340.0;
/// 캐릭터 양옆의 여백. 큰 몸짓이 잘리지 않게 한다.
const SIDE_MARGIN: f64 = 50.0;
/// 처음 켰을 때 화면 오른쪽 끝에서 띄우는 거리
const HOME_MARGIN: f64 = 24.0;

/// 모니터 하나. 작업 표시줄을 뺀 영역을 쓴다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub work_area: Rect,
    /// 화면 배율. 150%면 1.5다.
    pub scale_factor: f64,
}

/// 캐릭터가 서 있는 자리. 창의 아래쪽 가운데다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    pub x: i32,
    pub y: i32,
}

impl Anchor {
    pub fn of(window: Rect) -> Self {
        Self {
            x: window.x.saturating_add_unsigned(window.width / 2),
            y: window.bottom(),
        }
    }
}

/// 창에서 화면 밖으로 나간 길이(논리 픽셀). 말풍선과 입력칸을 이만큼 안쪽에 그린다.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Insets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub window: Rect,
    /// 창을 놓은 모니터의 배율
    pub scale_factor: f64,
    /// 화면 밖으로 나가지 않게 고친 자리
    pub anchor: Anchor,
    pub insets: Insets,
}

/// 배율에 맞는 창의 너비와 높이(논리 픽셀).
pub fn window_size(scale: f64) -> (f64, f64) {
    let character = CHARACTER * scale;
    (
        (character + SIDE_MARGIN * 2.0).max(MIN_WIDTH),
        INPUT_HEIGHT + character + BUBBLE_HEIGHT,
    )
}

/// 창을 놓을 곳을 정한다. 자리를 정하지 않았으면 첫 번째 모니터의 오른쪽 아래에 둔다.
///
/// 옆으로는 몸의 절반까지, 아래로는 4분의 1까지 화면 밖에 둘 수 있다. 아래로 더 내리면 화면 안으로
/// 올려 그린 입력칸이 얼굴까지 덮는다. 모니터가 없으면 `None`이다.
pub fn place(anchor: Option<Anchor>, scale: f64, displays: &[Display]) -> Option<Placement> {
    let sized = |display: &Display| Sized::new(scale, display.scale_factor);
    let (display, anchor) = match anchor {
        Some(anchor) => {
            let distance = |display: &Display| {
                let (x, y) = sized(display).body_center(anchor);
                display.work_area.distance_to(x, y)
            };
            let nearest = displays
                .iter()
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
            (nearest, anchor)
        }
        None => {
            let display = displays.first()?;
            (display, sized(display).home(display.work_area))
        }
    };
    let size = sized(display);
    let anchor = size.keep_visible(anchor, display.work_area);
    let window = size.window(anchor);
    Some(Placement {
        window,
        scale_factor: display.scale_factor,
        anchor,
        insets: insets(window, display),
    })
}

/// 모니터 배율까지 곱한 길이.
struct Sized {
    width: u32,
    height: u32,
    character: i32,
    input: i32,
    margin: i32,
}

impl Sized {
    fn new(scale: f64, scale_factor: f64) -> Self {
        let (width, height) = window_size(scale);
        let pixels = |length: f64| (length * scale_factor).round();
        Self {
            width: pixels(width) as u32,
            height: pixels(height) as u32,
            character: pixels(CHARACTER * scale) as i32,
            input: pixels(INPUT_HEIGHT) as i32,
            margin: pixels(HOME_MARGIN) as i32,
        }
    }

    fn home(&self, area: Rect) -> Anchor {
        Anchor {
            x: area
                .right()
                .saturating_sub(self.margin)
                .saturating_sub_unsigned(self.width / 2),
            y: area.bottom(),
        }
    }

    fn body_center(&self, anchor: Anchor) -> (i32, i32) {
        let y = anchor.y.saturating_sub(self.input + self.character / 2);
        (anchor.x, y)
    }

    fn keep_visible(&self, anchor: Anchor, area: Rect) -> Anchor {
        let highest = area.y + self.character + self.input;
        let lowest = area.bottom() + self.character / 4 + self.input;
        Anchor {
            x: anchor.x.min(area.right()).max(area.x),
            // 화면이 캐릭터보다 작으면 머리가 보이는 쪽을 고른다.
            y: anchor.y.min(lowest).max(highest),
        }
    }

    fn window(&self, anchor: Anchor) -> Rect {
        Rect {
            x: anchor.x.saturating_sub_unsigned(self.width / 2),
            y: anchor.y.saturating_sub_unsigned(self.height),
            width: self.width,
            height: self.height,
        }
    }
}

fn insets(window: Rect, display: &Display) -> Insets {
    let area = display.work_area;
    let outside = |pixels: i32| f64::from(pixels.max(0)) / display.scale_factor;
    Insets {
        top: outside(area.y - window.y),
        right: outside(window.right() - area.right()),
        bottom: outside(window.bottom() - area.bottom()),
        left: outside(area.x - window.x),
    }
}

/// 마우스로 누를 수 있는 곳. 창의 왼쪽 위에서 잰 논리 픽셀이다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HitRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl HitRegion {
    /// `x`와 `y`는 창의 왼쪽 위에서 잰 논리 픽셀이다.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// 캐릭터를 끌려고 잡은 곳. 창의 왼쪽 위에서 잰 논리 픽셀이다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Grip {
    pub x: f64,
    pub y: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 작업 표시줄이 아래에 있는 1920x1080 모니터
    const MAIN: Display = Display {
        work_area: Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1032,
        },
        scale_factor: 1.0,
    };
    /// 왼쪽에 붙어 있는 150% 배율의 4K 모니터
    const LEFT: Display = Display {
        work_area: Rect {
            x: -3840,
            y: -200,
            width: 3840,
            height: 2088,
        },
        scale_factor: 1.5,
    };

    fn at(x: i32, y: i32, scale: f64, displays: &[Display]) -> Placement {
        place(Some(Anchor { x, y }), scale, displays).unwrap()
    }

    #[test]
    fn starts_at_the_bottom_right_of_the_main_monitor() {
        let placed = place(None, 1.0, &[MAIN, LEFT]).unwrap();
        assert_eq!(placed.window.right(), 1920 - 24);
        assert_eq!(placed.window.bottom(), 1032);
        assert_eq!((placed.window.width, placed.window.height), (340, 600));
        assert_eq!(placed.insets, Insets::default());
        assert_eq!(place(None, 1.0, &[]), None);
    }

    #[test]
    fn resizing_keeps_the_feet_in_place() {
        for scale in [0.5, 0.7, 1.0, 1.3, 2.0] {
            let placed = at(900, 900, scale, &[MAIN]);
            assert_eq!(placed.anchor, Anchor { x: 900, y: 900 });
            assert_eq!(Anchor::of(placed.window), placed.anchor);
        }
        assert_eq!(window_size(2.0), (580.0, 840.0));
        assert_eq!(window_size(0.5), (340.0, 480.0));
    }

    #[test]
    fn uses_the_scale_of_the_monitor_it_stands_on() {
        let placed = at(-2000, 1500, 1.0, &[MAIN, LEFT]);
        assert_eq!(placed.anchor, Anchor { x: -2000, y: 1500 });
        assert_eq!((placed.window.width, placed.window.height), (510, 900));
        assert_eq!(placed.scale_factor, 1.5);
        assert_eq!(at(800, 900, 1.0, &[MAIN, LEFT]).window.width, 340);
    }

    #[test]
    fn comes_back_when_its_monitor_is_gone() {
        // 왼쪽 모니터에 세워 두었는데 모니터를 뺐다.
        let placed = at(-2000, 1500, 1.0, &[MAIN]);
        assert_eq!(placed.anchor.x, 0);
        assert!(placed.anchor.y <= 1032 + 60 + 58);
        // 다시 연결하면 원래 자리로 돌아간다.
        assert_eq!(at(-2000, 1500, 1.0, &[MAIN, LEFT]).anchor.x, -2000);
    }

    #[test]
    fn keeps_the_head_on_the_screen() {
        // 위로 끝까지 올려도 머리는 화면 안에 있고, 말풍선은 아래로 내려 그린다.
        let top = at(960, 0, 1.0, &[MAIN]);
        assert_eq!(top.anchor.y, 240 + 58);
        assert_eq!(top.window.y, -302);
        assert_eq!(top.insets.top, 302.0);
        // 아래로 내려도 얼굴이 보이고, 입력칸은 위로 올려 그린다.
        let bottom = at(960, 5000, 1.0, &[MAIN]);
        assert_eq!(bottom.anchor.y, 1032 + 60 + 58);
        assert_eq!(bottom.insets.bottom, 118.0);
        // 화면이 캐릭터보다 작아도 머리가 먼저다.
        let tiny = Display {
            work_area: Rect {
                height: 200,
                ..MAIN.work_area
            },
            ..MAIN
        };
        assert_eq!(at(960, 5000, 2.0, &[tiny]).anchor.y, 480 + 58);
    }

    #[test]
    fn reports_how_much_is_off_the_sides_in_css_pixels() {
        let right = at(5000, 900, 1.0, &[MAIN]);
        assert_eq!(right.anchor.x, 1920);
        assert_eq!((right.insets.left, right.insets.right), (0.0, 170.0));
        let left = at(-9000, 900, 1.0, &[LEFT]);
        assert_eq!(left.anchor.x, -3840);
        // 실제로는 255픽셀이지만 배율이 150%라서 CSS로는 170픽셀이다.
        assert_eq!((left.insets.left, left.insets.right), (170.0, 0.0));
    }

    #[test]
    fn knows_where_it_can_be_clicked() {
        let region = HitRegion {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 50.0,
        };
        assert!(region.contains(10.0, 20.0));
        assert!(region.contains(109.9, 69.9));
        assert!(!region.contains(110.0, 30.0));
        assert!(!region.contains(50.0, 19.9));
    }
}
