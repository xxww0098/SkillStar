//! 壳写在信号里的那几样状态。
//!
//! 壳的元素树只在窗口内容里建一次（[`super::Shell::tree`]）：页面、页面的层、通知带
//! 这些常驻的东西不在每次重画的区域里，所以「哪一页在前」「通知带藏不藏」这类会变的
//! 事不能靠重画体现，只能写成信号，由 [`super::Shell::sync`] 每次同步时更新（变了才写）。
//! 常驻的东西用自己的样式绑定读它们；每次重画的区域读 [`tick`]，排在同步之后跑。
//!
//! 都是全应用一个信号（每个引擎一份）。只在引擎线程上读写；类型都包了一层新类型，
//! 免得和别处同类型的全局信号撞成同一个。

use nsh_core::prelude::*;

use crate::{i18n::Locale, nav::PageId};

/// 同步过的次数。
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Tick(pub u32);

/// 此刻在前的那一页；设置弹窗开着时各页都不在前（`None`）。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Current(pub Option<PageId>);

/// 侧栏的宽度（收起 / 展开两种）。
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Rail(pub f32);

/// 通知带此刻出不出。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct BandHidden(pub bool);

/// 当前页顶栏量到的高度。
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct BarHeight(pub f32);

/// 设置弹窗开没开。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct SettingsOpen(pub bool);

/// 界面的语言。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Language(pub Locale);

/// 托盘额度速览窗开没开（nsh `Window` 的 `open`，见 [`super::quota`]）。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct QuotaOpen(pub bool);

/// 每次重画的区域开头读它：同步写完这些信号之后才轮到它们。
pub(crate) fn tick() -> Signal<Tick> {
    global()
}

pub(crate) fn current_page() -> Signal<Current> {
    global()
}

pub(crate) fn rail_width() -> Signal<Rail> {
    global()
}

pub(crate) fn band_hidden() -> Signal<BandHidden> {
    global()
}

pub(crate) fn bar_height() -> Signal<BarHeight> {
    global()
}

pub(crate) fn settings_open() -> Signal<SettingsOpen> {
    global()
}

pub(crate) fn language() -> Signal<Language> {
    global()
}

pub(crate) fn quota_open() -> Signal<QuotaOpen> {
    global()
}

/// 同步跑完了一轮。
pub(crate) fn bumped() {
    let tick = tick();
    tick.update(|tick| tick.0 = tick.0.wrapping_add(1));
}

/// 写一样状态：和现有的一样就不写（全局信号的每次写都会通知）。不在引擎线程上（纯逻辑
/// 单测）没有全局信号：没什么可写，跳过。
pub(crate) fn publish<G: Default + PartialEq + Clone + 'static>(value: G) {
    let Some(signal): Option<Signal<G>> = try_global() else {
        return;
    };
    if signal.get_untracked() != value {
        signal.set(value);
    }
}
