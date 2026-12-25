//! 七个页面在壳上的登记处（D-144）。每个页面在自己的目录里实现 [`crate::shell::PageHost`]，
//! 到这里登记；壳只认 `PageHost`，不认识具体页面，页面之间的事走 [`crate::events`]。
//! 登记办法见 `docs/tech-docs/nsh-porting-guide.md`。
//!
//! 登记是逐个来的：壳带着少的页面也画得出来（侧栏、工作区、设置弹窗、菜单都在），
//! 没登记的那几页在导航里是空白的——搬新页面时用得上。

use std::rc::Rc;

use crate::{
    nav::PageId,
    shell::{PageHost, PageSlot},
};

pub(crate) mod accounts;
#[cfg(test)]
mod import_preview;
pub(crate) mod marketplace;
pub(crate) mod mcp;
pub(crate) mod my_skills;
pub(crate) mod projects;
pub(crate) mod settings;
pub(crate) mod skill_cards;

/// 常驻的页面，按 [`crate::nav::PageId::ALL`] 的顺序：市场页和它的发布者详情下钻页
/// 各占一位，共用一份任务簿记（[`marketplace::host::shared_jobs`]）。
///
/// `warmup_accounts`：账号页读回快照之后要不要紧接着补刷一次——托盘额度入口开着，或启动
/// 就落在账号页（Kit 壳的同一条判定）。
pub(crate) fn hosts(warmup_accounts: bool) -> Vec<PageSlot> {
    let jobs = marketplace::host::shared_jobs();
    vec![
        PageSlot {
            id: PageId::MySkills,
            host: Rc::new(my_skills::host::MySkillsHost::new()),
        },
        PageSlot {
            id: PageId::Marketplace,
            host: Rc::new(marketplace::host::MarketplaceHost::new(jobs.clone())),
        },
        PageSlot {
            id: PageId::SkillCards,
            host: Rc::new(skill_cards::host::SkillCardsHost::new()),
        },
        PageSlot {
            id: PageId::Projects,
            host: Rc::new(projects::host::ProjectsHost::new()),
        },
        PageSlot {
            id: PageId::Mcp,
            host: Rc::new(mcp::host::McpHost::new()),
        },
        PageSlot {
            id: PageId::Accounts,
            host: Rc::new(accounts::host::AccountsHost::new(warmup_accounts)),
        },
        PageSlot {
            id: PageId::PublisherDetail,
            host: Rc::new(marketplace::host::PublisherHost::new(jobs)),
        },
    ]
}

/// 壳的测试用（`shell/tests_pages.rs`）：七页都装着假桥建出来，在引擎线程上调（页面状态
/// 只能从界面上驱动）。要给某一页换一份夹具，用 `shell/tests_pages.rs` 的 `open_arranged`。
#[cfg(test)]
pub(crate) fn test_hosts() -> Vec<PageSlot> {
    vec![
        PageSlot {
            id: PageId::MySkills,
            host: my_skills::tests::fake_host(),
        },
        PageSlot {
            id: PageId::Marketplace,
            host: marketplace::tests::fake_host(),
        },
        PageSlot {
            id: PageId::SkillCards,
            host: skill_cards::tests::fake_host(),
        },
        PageSlot {
            id: PageId::Projects,
            host: projects::tests::fake_host(),
        },
        PageSlot {
            id: PageId::Mcp,
            host: mcp::tests::fake_host(),
        },
        PageSlot {
            id: PageId::Accounts,
            host: accounts::tests::fake_host(),
        },
        PageSlot {
            id: PageId::PublisherDetail,
            host: marketplace::tests::fake_publisher_host(),
        },
    ]
}

/// [`test_hosts`] 的设置页那一位。
#[cfg(test)]
pub(crate) fn test_settings() -> Option<Rc<dyn PageHost>> {
    Some(settings::tests::fake_host())
}

/// 设置页：不走路由，在壳的设置弹窗里。
pub(crate) fn settings() -> Option<Rc<dyn PageHost>> {
    Some(Rc::new(settings::host::SettingsHost::new()))
}
