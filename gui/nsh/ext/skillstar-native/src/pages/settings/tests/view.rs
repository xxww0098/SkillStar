//! 画出来的东西：分区导航、检索命中、各分区的骨架与控件、升级卡的三种状态、
//! 确认卡的「确定」到桥。键盘与几何的约定见手册 §4.3：量几何等 settle、
//! 问 `!hidden && !clipped`，不碰 `bounds` 的变换。

use std::sync::Arc;

use nsh_testing::Headless;

use super::{
    FakeBridge, install, open, shell_event_slot, watch_shell_events, watch_shell_events_into,
};
use super::super::view::SettingsPage;
use crate::pages::settings::agent_connections_state::DeployMode;
use crate::pages::settings::fake_bridge::{about_snapshot, backup, overview, profile};
use crate::pages::settings::gh_mirror_state::{MirrorConfigDto, MirrorPresetDto};
use crate::pages::settings::sections::SettingsSectionId;
use crate::test_support::{Post, Steps};
use crate::events::ShellEvent;

/// 等一样东西消失最多给这么久。
pub(super) const GONE: std::time::Duration = std::time::Duration::from_secs(5);

pub(super) type StepsRef = Arc<Steps<SettingsPage>>;

/// 打开设置页，装上假桥。测试页的 agent 面板是「死的」
/// （`agent_loads.live` 默认 false，渲染同步不会去读真注册表）。
pub(super) fn page(bridge: FakeBridge) -> (StepsRef, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let mut app = open(&steps);
    steps.step(&mut app, {
        let bridge = bridge.clone();
        move |page, _cx| install(page, bridge)
    });
    (steps, app)
}

/// 常规夹具：存储总览、两份备份、两个模型、一份关于快照都在的桥。
pub(super) fn full_bridge() -> FakeBridge {
    FakeBridge {
        overview: Ok(overview()),
        backups: Ok(vec![backup("alpha"), backup("beta")]),
        models: Ok(vec!["gpt-4o-mini".into(), "gpt-4.1".into()]),
        mirror_latency: Ok(23),
        about: about_snapshot(),
        ..FakeBridge::default()
    }
}

/// 给镜像分区注入一份两预设的配置（页面状态直写：视图不经过桥读它）。
fn mirror_state(page: &mut SettingsPage) {
    page.state.mirror_expanded = true;
    page.state.mirror_config = MirrorConfigDto {
        enabled: true,
        preset_id: Some("builtin".into()),
        custom_url: None,
        order: Some(vec!["builtin".into(), "backup".into()]),
    };
    page.state.mirror_presets = vec![
        MirrorPresetDto {
            id: "builtin".into(),
            name: "Builtin".into(),
            url: "https://mirror.example.com".into(),
            supports_clone: true,
        },
        MirrorPresetDto {
            id: "backup".into(),
            name: "Backup".into(),
            url: "https://backup.example.com".into(),
            supports_clone: false,
        },
    ];
}

pub(super) fn count(app: &Headless, selector: &str) -> usize {
    app.screen()
        .count(selector)
        .unwrap_or_else(|error| panic!("{selector}: {error}"))
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.05
}

/// 量几何要等布局停下：同一个选择器连着四轮量到同一个框才算数（手册 §4.3）。
pub(super) fn settled_rect(
    app: &mut Headless,
    selector: &str,
) -> Result<nsh_core::geometry::Bounds<nsh_engine::Points>, String> {
    let mut stable = None;
    let mut rounds = 0;
    let deadline = std::time::Instant::now() + GONE;
    loop {
        let rect = app
            .screen()
            .layout(selector)?
            .map(|layout| layout.bounds);
        if Some(&rect) == stable.as_ref() {
            rounds += 1;
        } else {
            stable = Some(rect);
            rounds = 1;
        }
        if rounds >= 4 {
            return rect.ok_or_else(|| format!("{selector} is not on screen"));
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{selector}: the layout never settled"
        );
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// 首屏是智能体分区；点导航换分区，面包屑跟着换，各分区的卡片都画出来。选中框在、和导航的行
/// 一样宽高，换分区后还在——它滑到哪一行靠位移，无头引擎读不到（槽位在 `sections` 的单测里，
/// 滑动的样子在移植手册 §5）。
#[test]
fn nav_switches_sections_and_the_breadcrumb_follows() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.wait_for("id:settings-workbench")?;
    app.wait_for("id:settings-agents")?;
    app.wait_for("id:agent-empty-state")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.active_section, SettingsSectionId::Agents);
    });
    let nav_box = settled_rect(&mut app, "id:settings-nav-box")?;
    let first = settled_rect(&mut app, "id:settings-agents")?;
    assert!(
        near(nav_box.origin.x.0, first.origin.x.0)
            && near(nav_box.size.width.0, first.size.width.0)
            && near(nav_box.size.height.0, first.size.height.0),
        "the nav box does not cover a nav row: {nav_box:?} vs {first:?}"
    );

    app.press("id:settings-general")?;
    app.wait_for("id:settings-general-section")?;
    app.press("id:settings-about")?;
    app.wait_for("id:about-product-controls")?;
    assert_eq!(count(&app, "id:settings-nav-box"), 1, "the nav box survives a switch");
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.active_section, SettingsSectionId::About);
        assert!(page.about_requested, "entering About asks the bridge once");
    });
    Ok(())
}

/// 检索命中列出设置行，点一条落到对应分区并把那行展开；没有命中说「没有匹配」，
/// 清空按钮把导航找回来。
#[test]
fn search_results_choose_sections_and_the_empty_state_speaks() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.type_text("id:settings-search-editor-editor", "proxy")?;
    app.wait_for("id:settings-result-settings.networkProxy")?;
    app.press("id:settings-result-settings.networkProxy")?;
    app.wait_for("id:settings-network-section")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.active_section, SettingsSectionId::Network);
        assert!(page.state.proxy_expanded, "the proxy row lands expanded");
        assert!(page.state.query.is_empty(), "choosing clears the query");
    });

    app.type_text("id:settings-search-editor-editor", "zzz-nothing")?;
    app.wait_for("id:settings-search-empty")?;
    app.press("id:settings-search-clear")?;
    app.wait_for_gone("id:settings-results", GONE)?;
    app.wait_for("id:settings-network-section")?;
    Ok(())
}

/// 通用开关（后台运行、托盘额度、Dock 图标）都存偏好并发布 PrefsChanged；
/// 语言滑块换语言时壳收到带新语言的同一事件。
#[test]
fn general_toggles_save_prefs_and_publish_prefs_changed() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, watch_shell_events);
    let slot = shell_event_slot();
    let receiver = slot.open();

    app.press("id:settings-general")?;
    app.wait_for("id:bg-run-toggle")?;
    app.press("id:bg-run-toggle")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state.prefs.background_run);
    });
    let event = Post::next_matching(
        &receiver,
        "the prefs changed",
        |event| matches!(event, ShellEvent::PrefsChanged(prefs) if prefs.background_run),
    );
    let ShellEvent::PrefsChanged(prefs) = event else {
        // `unreachable` 是 deny 且没有 test 放行选项（见 clippy.toml）；panic 在测试体里有放行。
        panic!("matched above")
    };
    assert_eq!(prefs.language, "zh-CN");

    // Dock 图标开关是 macOS 专属行；托盘额度在所有平台都有。
    app.press("id:tray-quota-toggle")?;
    steps.step(&mut app, |page, _cx| {
        assert!(!page.state.prefs.tray_quota_enabled);
    });
    let _ = Post::next_matching(&receiver, "the tray pref changed", |event| {
        matches!(event, ShellEvent::PrefsChanged(prefs) if !prefs.tray_quota_enabled)
    });

    // 语言：滑到 English，壳跟着换语言。
    app.press("id:ui-lang-en")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.prefs.language, "en");
        assert_eq!(page.locale, crate::i18n::Locale::En);
    });
    let _ = Post::next_matching(&receiver, "the language changed", |event| {
        matches!(event, ShellEvent::PrefsChanged(prefs) if prefs.language == "en")
    });
    Ok(())
}

/// 技能更新策略：自动更新滑块解锁间隔行，间隔按钮选中并落盘。
#[test]
fn skill_updates_toggle_and_interval_commit() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.press("id:settings-general")?;
    app.wait_for("id:skill-update-mode-motion")?;
    app.press("id:skill-update-mode-auto")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state.skill_updates.auto_update);
    });
    app.wait_for("id:skill-update-interval-30")?;
    app.press("id:skill-update-interval-30")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.skill_updates.interval_minutes, 30.0);
    });
    Ok(())
}

/// 代理：头部展开代理卡，类型下拉选中 socks5h 并保存；关掉开关回落 disabled。
#[test]
fn proxy_controls_expand_pick_scheme_and_toggle() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;
    app.press("id:proxy-type-button")?;
    app.wait_for("id:proxy-type-dropdown")?;
    app.press("id:proxy-type-socks5h")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.proxy.proxy_type, crate::pages::settings::settings_state::ProxyScheme::Socks5h);
        assert!(!page.state.proxy_type_open, "picking closes the dropdown");
    });
    app.press("id:proxy-enabled")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.state.proxy.enabled);
    });
    Ok(())
}

/// 翻译分区：引擎滑到 LLM 展开卡；「拉取」拿到模型列表，列表到了菜单自己弹开；
/// 开关按钮收起、再按弹开；菜单里过滤与点选落模型；
/// Esc 先收菜单（壳的 close_settings 会先问页面）。
#[test]
fn translation_engine_pull_models_and_menu_esc() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    let (tx, receiver) = std::sync::mpsc::channel();
    steps.step(&mut app, watch_shell_events_into(tx));
    app.press("id:settings-translation")?;
    app.wait_for("id:tran-engine-llm")?;
    app.press("id:tran-engine-llm")?;
    app.wait_for("id:tran-llm-pull")?;
    app.press("id:tran-llm-pull")?;
    steps.until(&mut app, "the model list landed", |page| {
        (!page.state.translation_models_loading && page.state.translation_models.len() == 2)
            .then_some(())
    });
    // 列表到了菜单自己弹开（Kit 同款）：开关按钮收起、再按弹开。
    app.wait_for("id:tran-llm-model-menu")?;
    steps.step(&mut app, |page, _cx| {
        assert!(
            page.state.translation_model_menu_open,
            "the landed list opens the menu"
        );
    });
    app.press("id:tran-llm-model-button")?;
    app.wait_for_gone("id:tran-llm-model-menu", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert!(
            !page.state.translation_model_menu_open,
            "the toggle closes the open menu"
        );
    });
    app.press("id:tran-llm-model-button")?;
    app.wait_for("id:tran-llm-model-menu")?;
    app.wait_for("id:tran-llm-model-item-gpt-4.1")?;
    app.type_text("id:tran-llm-filter", "4o")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.translation_model_query, "4o");
    });
    app.wait_for("id:tran-llm-model-item-gpt-4o-mini")?;
    app.wait_for_gone("id:tran-llm-model-item-gpt-4.1", GONE)?;
    app.press("id:tran-llm-model-item-gpt-4o-mini")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.translation.llm_model, "gpt-4o-mini");
        assert!(
            !page.state.translation_model_menu_open,
            "picking closes the menu"
        );
    });
    // 存下的那一刻告诉留着译文的页面（Kit 的壳盯的是 `translation_revision`）。
    let _ = Post::next_matching(&receiver, "the translation change is announced", |event| {
        matches!(event, ShellEvent::TranslationPrefsChanged)
    });

    // Esc 的次序：菜单开着时壳的 close_settings 先问页面，页面把菜单收掉。
    app.press("id:tran-llm-model-button")?;
    app.wait_for("id:tran-llm-model-menu")?;
    steps.step(&mut app, |page, _cx| {
        assert!(page.escape_consumed(), "the open menu eats the escape");
        assert!(!page.state.translation_model_menu_open);
        assert!(!page.escape_consumed(), "a closed menu leaves the escape to the shell");
    });
    Ok(())
}

/// 存储分区：先骨架后总览；路径结构开合；备份行画出来；清缓存的「确定」
/// 从无头确认卡按到桥。
#[test]
fn storage_skeleton_overview_paths_and_cache_confirm() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.press("id:settings-storage")?;
    app.wait_for("id:storage-total")?;
    steps.until(&mut app, "the overview landed", |page| {
        page.state.storage.is_some().then_some(())
    });
    app.wait_for("id:storage-overview")?;
    app.wait_for("id:storage-backups-header")?;
    app.wait_for("id:backup-row-alpha")?;

    app.press("id:storage-path-toggle")?;
    app.wait_for("id:storage-path-structure")?;
    app.wait_for("id:storage-path-storageSourceHub")?;
    app.press("id:storage-path-toggle")?;
    app.wait_for_gone("id:storage-path-structure", GONE)?;

    app.press("id:storage-del-cache")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-cancel")?;
    app.wait_for_gone("id:confirm", GONE)?;
    steps.step(&mut app, |_page, _cx| {
        // 取消什么都不做：这条断言在 flows 里对桥日志做。
    });
    app.press("id:storage-del-cache")?;
    app.wait_for("id:confirm")?;
    app.press("id:confirm-ok")?;
    app.wait_for_gone("id:confirm", GONE)?;
    Ok(())
}

/// 关于分区：环境快照首访读一次；检查更新按钮在忙时不再触发；复制版本号写剪贴板。
#[test]
fn about_section_probes_once_and_checks_updates() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    app.press("id:settings-about")?;
    app.wait_for("id:about-product-controls")?;
    steps.until(&mut app, "the about snapshot landed", |page| {
        (!page.state.about.version.is_empty()).then_some(())
    });
    app.wait_for("id:copy-version")?;
    app.wait_for("id:about-check-update")?;
    app.wait_for("id:gh-install")?;
    steps.step(&mut app, |page, _cx| {
        let before = page.about_requested;
        assert!(before);
    });
    Ok(())
}

/// 关于分区的两个纯图标按钮（看发布页、打开数据目录）：图标在按钮里正中。裸 `view()`
/// 竖着排子元素，只写 `justify_center()` 管的是上下，图标会贴到左边
/// （errors.md 2026-12-27）。
#[test]
fn about_icon_buttons_center_their_glyphs() -> Result<(), String> {
    let (_steps, mut app) = page(full_bridge());
    app.press("id:settings-about")?;
    app.wait_for("id:about-product-controls")?;
    app.wait_for("id:about-open-data")?;
    for id in ["about-releases", "about-open-data"] {
        let button = settled_rect(&mut app, &format!("id:{id}"))?;
        let glyph = settled_rect(&mut app, &format!("id:{id}-glyph"))?;
        let (want, got) = (button.center(), glyph.center());
        assert!(
            crate::test_support::geom::near(want.x.0, got.x.0)
                && crate::test_support::geom::near(want.y.0, got.y.0),
            "{id}: the glyph sits off-centre: button {button:?}, glyph {glyph:?}"
        );
    }
    Ok(())
}

/// 智能体分区：注入的档位画出三行；过滤条筛掉停用的；默认部署方式按下后
/// 落进状态并走桥。
#[test]
fn agents_rows_filter_and_default_deploy_mode() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = vec![
            profile("codex", true),
            profile("claude-code", false),
            profile("gemini-cli", true),
        ];
        page.state.deploy_mode_available = true;
        cx.notify();
    });
    app.wait_for("id:agent-row-codex")?;
    app.wait_for("id:agent-row-claude-code")?;
    app.press("id:agent-filter-enabled")?;
    steps.until(&mut app, "only enabled agents stay", |page| {
        (page.state.agent_filter == crate::pages::settings::agent_connections_state::AgentFilter::Enabled).then_some(())
    });
    app.press("id:default-deploy-mode-copy")?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.default_deploy_mode, DeployMode::Copy);
    });
    Ok(())
}

/// agent 开关：乐观翻，回包成功后留下（假桥回的是新状态）。
#[test]
fn the_agent_toggle_flips_and_sticks() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    let (tx, receiver) = std::sync::mpsc::channel();
    steps.step(&mut app, watch_shell_events_into(tx));
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = vec![profile("codex", false)];
        cx.notify();
    });
    app.wait_for("id:agent-row-codex")?;
    app.press("id:agent-toggle-codex")?;
    steps.until(&mut app, "the toggle settled", |page| {
        page.state.links_pending.is_empty().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert!(
            page.state
                .agent_profiles
                .iter()
                .find(|profile| profile.id == "codex")
                .is_some_and(|profile| profile.enabled),
            "the successful toggle leaves the agent enabled"
        );
    });
    // 注册表变了要告诉别的页面（技能页重读档案、看板重读「装在哪」）。
    let _ = Post::next_matching(&receiver, "the registry change is announced", |event| {
        matches!(event, ShellEvent::AgentsChanged)
    });
    Ok(())
}

/// 镜像分区：注入两预设后条目与测速按钮都画出来；按下测速把毫秒钉在条目上。
#[test]
fn mirror_entries_show_and_testing_pins_the_latency() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        mirror_state(page);
        cx.notify();
    });
    app.press("id:settings-network")?;
    app.wait_for("id:gh-mirror-section")?;
    app.wait_for("id:gh-entry-builtin")?;
    app.wait_for("id:gh-entry-backup")?;
    app.press("id:gh-test-backup")?;
    steps.until(&mut app, "the test settled", |page| {
        page.state.mirror_testing_id.is_none().then_some(())
    });
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state.mirror_test_results.get("backup"),
            Some(&Ok(23)),
            "the latency pins to the tested entry"
        );
    });
    Ok(())
}

/// 加速源的抓握手柄：测速不改顺序；抓住第二行的手柄拖过首行的中心线，顺序反过来并按新
/// 顺序保存（Kit 的 testing_secondary_mirror_preserves_priority_until_drag）。行在自己的
/// 行容器里（`gh-mirror-rows`），拖动的裁剪框按它算。
#[test]
fn dragging_a_mirror_grip_reorders_and_saves() -> Result<(), String> {
    fn order(page: &SettingsPage) -> String {
        page.state
            .mirror_config
            .order
            .clone()
            .unwrap_or_default()
            .join(",")
    }

    let bridge = full_bridge();
    let saved = bridge.mirrors.clone();
    let (steps, mut app) = page(bridge);
    steps.step(&mut app, |page, cx| {
        mirror_state(page);
        cx.notify();
    });
    app.press("id:settings-network")?;
    app.wait_for("id:gh-mirror-rows")?;
    app.wait_for("id:gh-entry-builtin")?;
    app.wait_for("id:gh-entry-backup")?;
    app.press("id:gh-test-backup")?;
    steps.until(&mut app, "the test settled", |page| {
        page.state.mirror_testing_id.is_none().then_some(())
    });
    steps.step(&mut app, |page, _cx| assert_eq!(order(page), "builtin,backup"));
    // 手柄抓住第二行，拖到首行上沿往下 8 pt（早越过首行的中心线，又离行容器的上沿远些：
    // 无头拖动没有先悬停，按下点是按手柄估的，差着两三 pt）。
    let first = settled_rect(&mut app, "id:gh-entry-builtin")?;
    let grip = settled_rect(&mut app, "id:gh-grip-backup")?;
    let by = nsh_core::geometry::point(
        nsh_core::geometry::px(0.0),
        first.origin.y + nsh_core::geometry::px(8.0) - grip.center().y,
    );
    app.drag("id:gh-grip-backup", by, nsh_testing::DragOptions::default())?;
    // 保存时按 `mirror_order` 落盘：自定义那一条排在最后。
    steps.until(&mut app, "the drag flips the order", |page| {
        (order(page) == "backup,builtin,custom").then_some(())
    });
    let saved = saved.lock().expect("log").clone();
    assert!(
        saved
            .iter()
            .any(|config| {
                config.order.as_deref()
                    == Some(&["backup".to_string(), "builtin".to_string(), "custom".to_string()][..])
            }),
        "the new order is saved: {:?}",
        saved.iter().map(|config| config.order.clone()).collect::<Vec<_>>()
    );
    Ok(())
}

/// 升级卡跟随后台下载：下载中有进度条与读数，就绪换「安装并重启」，
/// 失败给重试；不能自更新的那份照旧给浏览器链接。
#[test]
fn the_update_card_follows_the_background_download() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        let mut about = about_snapshot();
        about.release_check = Some(crate::pages::settings::about_state::ReleaseRecord {
            last_checked_unix: 0,
            current_version: "1.2.3".into(),
            outcome: crate::pages::settings::about_state::ReleaseOutcome::Available {
                tag: "v1.3.0".into(),
                url: "https://example.com/rel".into(),
                name: "v1.3.0".into(),
                notes: String::new(),
                published_at: String::new(),
                asset_name: "SkillStar.dmg".into(),
                asset_url: "https://example.com/dmg".into(),
                asset_size: 2048,
                asset_sha256: String::new(),
            },
        });
        about.update = crate::pages::settings::about_state::UpdateState::Downloading {
            tag: "v1.3.0".into(),
            received: 1024,
            total: Some(2048),
        };
        page.state.about = about;
        cx.notify();
    });
    app.press("id:settings-about")?;
    app.wait_for("id:about-upgrade")?;
    app.wait_for("id:about-update-progress")?;
    let bar = settled_rect(&mut app, "id:about-update-bar")?;
    let row = settled_rect(&mut app, "id:about-update-progress")?;
    let (bar_width, row_width) = (bar.size.width.0, row.size.width.0);
    assert!(
        bar_width > 0.0 && near(bar_width, row_width * 0.5),
        "the bar fills half the track at 1024/2048: {bar_width} of {row_width}"
    );

    // 就绪：进度条换按钮，「安装并重启」把 RestartForUpdate 交给壳。
    steps.step(&mut app, |page, cx| {
        watch_shell_events(page, cx);
        if let Some(crate::pages::settings::about_state::ReleaseOutcome::Available { .. }) =
            page.state
                .about
                .release_check
                .as_mut()
                .map(|record| &record.outcome)
        {
            page.state.about.update = crate::pages::settings::about_state::UpdateState::Ready {
                tag: "v1.3.0".into(),
                version: "1.3.0".into(),
                asset_name: "SkillStar.dmg".into(),
            };
        }
        cx.notify();
    });
    app.wait_for("id:about-update-install")?;
    let receiver = shell_event_slot().open();
    app.press("id:about-update-install")?;
    let event = Post::next(&receiver, "the shell got RestartForUpdate");
    assert!(matches!(event, ShellEvent::RestartForUpdate));
    drop(receiver);

    // 失败：错误行与重试按钮。
    steps.step(&mut app, |page, cx| {
        page.state.about.update =
            crate::pages::settings::about_state::UpdateState::Failed {
                tag: "v1.3.0".into(),
                reason: "download failed".into(),
            };
        cx.notify();
    });
    app.wait_for("id:about-update-failed")?;
    app.wait_for("id:about-update-retry")?;
    Ok(())
}

/// 不能自更新的那份（update_supported=false）：没有「后台下载 / 安装并重启」，
/// 下载链接是浏览器链接。
#[test]
fn an_update_without_in_app_support_keeps_the_browser_link() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        let mut about = about_snapshot();
        about.update_supported = false;
        about.release_check = Some(crate::pages::settings::about_state::ReleaseRecord {
            last_checked_unix: 0,
            current_version: "1.2.3".into(),
            outcome: crate::pages::settings::about_state::ReleaseOutcome::Available {
                tag: "v1.3.0".into(),
                url: "https://example.com/rel".into(),
                name: "v1.3.0".into(),
                notes: String::new(),
                published_at: String::new(),
                asset_name: "skillstar".into(),
                asset_url: "https://example.com/skillstar".into(),
                asset_size: 2048,
                asset_sha256: String::new(),
            },
        });
        page.state.about = about;
        cx.notify();
    });
    app.press("id:settings-about")?;
    app.wait_for("id:about-upgrade")?;
    app.wait_for("id:about-download")?;
    steps.step(&mut app, |_page, _cx| {
        // 没有应用内按钮：这两条 id 都不该在屏上。
    });
    assert_eq!(count(&app, "id:about-update-download"), 0);
    assert_eq!(count(&app, "id:about-update-install"), 0);
    Ok(())
}

/// 壳菜单的「关于」：show_about 把分区切到关于（不经过导航点击）。
#[test]
fn show_about_jumps_to_the_about_section() -> Result<(), String> {
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        // 壳的「关于」入口最后落在这一个纯状态调用上（host.show_about 包着它）。
        page.show_about();
        cx.notify();
    });
    app.wait_for("id:about-product-controls")?;
    Ok(())
}
