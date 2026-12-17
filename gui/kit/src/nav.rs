//! 应用路由、技能导航与选中背景的位置计算。

use crate::layout::{PANEL_BORDER_X, RAIL_COLLAPSED_W, RAIL_W, SHELL_GAP};
use crate::theme::Token;

/// 页面路由 id。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PageId {
    MySkills,
    Marketplace,
    SkillCards,
    Projects,
    Mcp,
    Accounts,
    /// 市场下钻页（不由 Sidebar 出）：`SelectPublisher` 推的。
    PublisherDetail,
}

impl PageId {
    /// 全部 7 个路由（`PAGES` 的顺序）。
    pub const ALL: [PageId; 7] = [
        PageId::MySkills,
        PageId::Marketplace,
        PageId::SkillCards,
        PageId::Projects,
        PageId::Mcp,
        PageId::Accounts,
        PageId::PublisherDetail,
    ];

    /// 与 TS 字符串字面量相同的 id。
    pub const fn id(self) -> &'static str {
        match self {
            PageId::MySkills => "my_skills",
            PageId::Marketplace => "marketplace",
            PageId::SkillCards => "skill_cards",
            PageId::Projects => "projects",
            PageId::Mcp => "mcp",
            PageId::Accounts => "accounts",
            PageId::PublisherDetail => "publisher_detail",
        }
    }

    pub fn from_id(id: &str) -> Option<PageId> {
        PageId::ALL.into_iter().find(|page| page.id() == id)
    }
}

/// 侧栏的两种模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RailMode {
    /// 技能页组。
    #[default]
    Skills,
    /// 账号供应商组。
    Accounts,
}

/// 一条 Skills 导航项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NavItem {
    pub id: PageId,
    /// `sidebar.*` 的词典键（[crate::i18n::t]）。
    pub label_key: &'static str,
    /// TS 侧 `IconName` 的字面名（GPUI 图标映射在后续阶段定）。
    pub icon: &'static str,
    /// 选中时字形的颜色 token。
    pub icon_color: Token,
    /// 测试与选中弹簧的稳定 id。
    pub dom_id: &'static str,
}

/// Sidebar 的 Skills 模式入口。
pub const SKILLS_NAV: [NavItem; 5] = [
    NavItem { id: PageId::MySkills, label_key: "sidebar.skills", icon: "sparkle", icon_color: Token::Amber, dom_id: "nav-skills" },
    NavItem { id: PageId::Marketplace, label_key: "sidebar.market", icon: "store", icon_color: Token::AccentFg, dom_id: "nav-market" },
    NavItem { id: PageId::SkillCards, label_key: "sidebar.groups", icon: "deck", icon_color: Token::Violet, dom_id: "nav-decks" },
    NavItem { id: PageId::Projects, label_key: "sidebar.projects", icon: "briefcase", icon_color: Token::Ok, dom_id: "nav-projects" },
    NavItem { id: PageId::Mcp, label_key: "sidebar.mcp", icon: "server", icon_color: Token::CyanFg, dom_id: "nav-mcp" },
];

/// 这个页面归哪个侧栏行：publisher detail 映射到 market 行。
pub fn rail_page(page: PageId) -> PageId {
    if page == PageId::PublisherDetail {
        PageId::Marketplace
    } else {
        page
    }
}

/// Skills 导航里该页的下标；没有该行时为 `None`。
pub fn skills_nav_slot(page: PageId) -> Option<usize> {
    let rail = rail_page(page);
    SKILLS_NAV.iter().position(|item| item.id == rail)
}

/// 选中盒是否显示。
pub fn nav_box_shown(page: PageId) -> bool {
    skills_nav_slot(page).is_some()
}

/// 该行字形的强调度。
pub fn nav_emphasis(index: usize, slot: usize, opacity: f32) -> f32 {
    let delta = (slot as f32 - index as f32).abs();
    let near = (1.0 - delta).clamp(0.0, 1.0);
    near * opacity.clamp(0.0, 1.0)
}

/// 主面板内部宽度。
pub fn shell_panel_inner_width(shell_width: f32, collapsed: bool) -> f32 {
    if shell_width <= 0.0 {
        return 0.0;
    }
    let rail = if collapsed { RAIL_COLLAPSED_W } else { RAIL_W };
    (shell_width - SHELL_GAP * 3.0 - rail - PANEL_BORDER_X).max(0.0)
}

/// 壳的导航状态：`currentPage` / `railMode` / `collapsed` / `settingsOpen` / `navSlot`。
#[derive(Clone, Debug, PartialEq)]
pub struct ShellState {
    pub current_page: PageId,
    pub rail_mode: RailMode,
    pub collapsed: bool,
    pub settings_open: bool,
    /// 选中盒所在行（`navSlot`）。
    pub nav_slot: usize,
    /// 壳根宽度（onLayout 量到，`shellWidth`）。
    pub shell_width: f32,
}

impl Default for ShellState {
    fn default() -> Self {
        // 调试/截屏用：SKILLSTAR_UI_PAGE=marketplace|accounts|...|settings 可在启动时
        // 落到指定页，缺省仍是「技能」。不设置时行为与原先逐字段相等。
        let requested = std::env::var("SKILLSTAR_UI_PAGE").unwrap_or_default();
        let settings_open = requested == "settings";
        let current_page = PageId::from_id(&requested).unwrap_or(PageId::MySkills);
        let rail_mode = if current_page == PageId::Accounts { RailMode::Accounts } else { RailMode::Skills };
        let nav_slot = skills_nav_slot(current_page).unwrap_or(0);
        Self { current_page, rail_mode, collapsed: false, settings_open, nav_slot, shell_width: 0.0 }
    }
}

impl ShellState {
    /// 切换主页面。设置弹窗通过 [Self::open_settings] 单独打开。
    pub fn set_current_page(&mut self, page: PageId) {
        self.settings_open = false;
        self.rail_mode = if page == PageId::Accounts { RailMode::Accounts } else { RailMode::Skills };
        if let Some(slot) = skills_nav_slot(page) {
            self.nav_slot = slot;
        }
        self.current_page = page;
    }

    pub fn open_settings(&mut self) {
        self.settings_open = true;
    }

    /// 切模式；当前页不在该模式时落到该模式第一页。
    pub fn set_rail_mode(&mut self, mode: RailMode) {
        self.rail_mode = mode;
        let ok = match mode {
            RailMode::Skills => self.current_page != PageId::Accounts,
            RailMode::Accounts => self.current_page == PageId::Accounts,
        };
        if !ok {
            self.current_page = match mode {
                RailMode::Skills => PageId::MySkills,
                RailMode::Accounts => PageId::Accounts,
            };
        }
        if mode == RailMode::Skills {
            self.nav_slot = skills_nav_slot(self.current_page).unwrap_or(0);
        }
    }

    /// 当前面板内部宽度（读 [Self::shell_width] 与 [Self::collapsed]）。
    pub fn panel_inner_width(&self) -> f32 {
        shell_panel_inner_width(self.shell_width, self.collapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skills_nav_matches_the_ts_table() {
        assert_eq!(SKILLS_NAV.len(), 5);
        assert_eq!(SKILLS_NAV[0].dom_id, "nav-skills");
        assert_eq!(SKILLS_NAV[4].dom_id, "nav-mcp");
        assert_eq!(SKILLS_NAV[0].label_key, "sidebar.skills");
        assert_eq!(SKILLS_NAV[2].icon, "deck");
        assert_eq!(SKILLS_NAV[0].icon_color, Token::Amber);
    }

    #[test]
    fn slots_follow_rail_page_and_publisher_maps_to_market() {
        assert_eq!(skills_nav_slot(PageId::MySkills), Some(0));
        assert_eq!(skills_nav_slot(PageId::Marketplace), Some(1));
        assert_eq!(skills_nav_slot(PageId::Mcp), Some(4));
        assert_eq!(skills_nav_slot(PageId::Accounts), None);
        assert_eq!(skills_nav_slot(PageId::PublisherDetail), Some(1));
        assert_eq!(rail_page(PageId::PublisherDetail), PageId::Marketplace);
        assert!(!nav_box_shown(PageId::Accounts));
        assert!(nav_box_shown(PageId::PublisherDetail));
    }

    #[test]
    fn set_current_page_moves_rail_and_slot() {
        let mut state = ShellState::default();
        state.set_current_page(PageId::Mcp);
        assert_eq!(state.rail_mode, RailMode::Skills);
        assert_eq!(state.nav_slot, 4);
        state.set_current_page(PageId::Accounts);
        assert_eq!(state.rail_mode, RailMode::Accounts);
        state.set_current_page(PageId::Marketplace);
        assert_eq!(state.rail_mode, RailMode::Skills);
        assert_eq!(state.nav_slot, 1);
        assert!(!state.settings_open);
        state.open_settings();
        assert!(state.settings_open);
    }

    #[test]
    fn set_rail_mode_lands_on_the_modes_first_page() {
        let mut state = ShellState::default();
        state.set_rail_mode(RailMode::Accounts);
        assert_eq!(state.current_page, PageId::Accounts);
        state.set_rail_mode(RailMode::Skills);
        assert_eq!(state.current_page, PageId::MySkills);
        assert_eq!(state.nav_slot, 0);
    }

    #[test]
    fn panel_inner_width_matches_the_layout() {
        assert_eq!(shell_panel_inner_width(1286.0, false), 1080.0);
        assert_eq!(shell_panel_inner_width(1286.0, true), 1204.0);
        assert_eq!(shell_panel_inner_width(0.0, false), 0.0);
        let state = ShellState { shell_width: 1286.0, ..Default::default() };
        assert_eq!(state.panel_inner_width(), 1080.0);
    }

    #[test]
    fn emphasis_peaks_at_the_selected_row() {
        assert_eq!(nav_emphasis(2, 2, 1.0), 1.0);
        assert_eq!(nav_emphasis(1, 2, 1.0), 0.0);
        assert_eq!(nav_emphasis(2, 2, 0.0), 0.0);
    }
}
