//! 量画出来的东西：一块在屏上的地方，和「用户看不看得见」。
//!
//! 页面的几何用例共用这一套（项目页、卡组页）。无头引擎的 `layout` 给的是布局树里的框，
//! 不含入场变换；「在不在屏上」要问 `hidden` / `clipped`，不能数节点——nsh 不裁掉滚出
//! 视口的行，它们都在树里，只是标了「被裁」。

use nsh_testing::Headless;

/// 量到的一块：左上角和宽高（pt）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

/// 在屏上的那块地方；不在屏上、或者被藏起来，是错的。
pub fn rect(app: &Headless, selector: &str) -> Rect {
    let layout = app
        .screen()
        .layout(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
        .unwrap_or_else(|| panic!("{selector} is not on screen"));
    assert!(!layout.hidden, "{selector} is hidden");
    Rect {
        x: layout.bounds.origin.x.0,
        y: layout.bounds.origin.y.0,
        w: layout.bounds.size.width.0,
        h: layout.bounds.size.height.0,
    }
}

/// 等一块的地方停下来（连着几轮不变）再量：弹窗入场的那几帧卡片还在放大，刚挂上时
/// 量到的不算。最多等五秒。
pub fn settled_rect(app: &mut Headless, selector: &str) -> Rect {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut last = rect(app, selector);
    let mut same = 0;
    while same < 4 {
        assert!(
            std::time::Instant::now() < deadline,
            "{selector} never stopped moving: {last:?}"
        );
        if let Err(error) = app.wait(std::time::Duration::from_millis(16)) {
            panic!("{selector}: {error}");
        }
        let now = rect(app, selector);
        if now == last {
            same += 1;
        } else {
            same = 0;
        }
        last = now;
    }
    last
}

/// 用户看得见这一块：在布局树里，没被藏起来，也没被外面的滚动区裁掉。
pub fn visible(app: &Headless, selector: &str) -> bool {
    app.screen()
        .layout(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
        .is_some_and(|layout| !layout.hidden && !layout.clipped)
}

/// 用户按得到这一块：按在它身上的那一下打到它自己。它不接点击（禁用了、没有监听），
/// 或者按下去被外面替它接走（弹窗卡片兜住整张卡的点击），都是「按不到」。
///
/// 「按不到」别用 `app.press(sel).is_err()` 探：无头引擎只要求按点落得到它或它的哪个
/// 祖先耳朵上，被卡片兜住的按钮照样「按成功了」。
pub fn takes_presses(app: &Headless, selector: &str) -> bool {
    let Ok(id) = app.screen().id(selector) else {
        return false;
    };
    matches!(app.screen().press_target(selector), Ok(Some(target)) if target == id)
}

/// 两段长度说的是同一个刻度：布局量出来取整到整点，比对留一点容差。
pub fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.6
}

/// 一个视图里的字：它的无障碍名字（标签，没有标签就是里面的文字）。
pub fn label(app: &Headless, selector: &str) -> String {
    app.screen()
        .accessibility(Some(selector))
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
        .map(|node| node.name)
        .unwrap_or_default()
}
