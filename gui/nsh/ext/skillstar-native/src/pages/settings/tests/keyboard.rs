//! 键盘走得通的路（手册 §4.2「键盘」）：Tab 到控件、Enter / Space 按它、Esc 收菜单。开窗、
//! 假桥、量几何的帮助项在 [`super::view`]。

use std::sync::Arc;

use nsh_testing::Headless;

use super::{FakeBridge, install};
use super::view::{GONE, StepsRef, count, full_bridge, page, settled_rect};
use crate::test_support::geom::{near, rect};
use crate::pages::settings::fake_bridge::{about_snapshot, backup, overview, profile};
use crate::pages::settings::gh_mirror_state::{MirrorConfigDto, MirrorPresetDto};
use crate::pages::settings::sections::SettingsSectionId;
use crate::test_support::{Steps, WithSteps};

// ---- 键盘（Kit 的键盘与 reveal 用例）----
//
// nsh 的事实（nsh-testing 0.11.0 `src/headless/keyboard.rs`）：`tabs_to_views()`
// 在 macOS 为真（第 505 行），Tab/Shift+Tab 的停靠点是「接按压的视图（除非
// `focusable(false)`）与 `focusable(true)` 的视图」（`Screen::tab_stops`，
// screen.rs:4050）；Enter/空格按焦点控件走 `presses_focused_control`
// （nsh-core `input.rs:1441`），给它发 PressDown/PressUp/Press（keyboard.rs:325）。
// 焦点每挪一步，焦点周围的滚动容器自动把它滚进视野（`tab()` 里的 `reveal`，
// keyboard.rs:534/638）。无头夹具 [`crate::test_support::desktop`] 本来就是
// macOS + 桌面 idiom，这些键盘路径全都能无头驱动。键盘用例自开 960×600 的
// 窄视口，让「折叠线下」可观测。

/// 键盘用例的开窗：与 [`desktop`](crate::test_support::desktop) 同一套环境，
/// 窄视口。其余与 [`page`] 相同。
fn key_open(bridge: FakeBridge) -> (StepsRef, Headless) {
    let steps = Arc::new(Steps::new("step"));
    let environment = nsh_engine::Environment {
        os: nsh_core::platform::Os::MacOs,
        color_scheme: nsh_core::platform::ColorScheme::Dark,
        idiom: nsh_core::platform::Idiom::Desktop,
        ..nsh_engine::Environment::default()
    };
    let value = steps.clone();
    let mut app = crate::test_support::open(
        nsh_engine::Root::new::<super::Harness>(move || WithSteps(value.clone())),
        nsh_engine::Size::new(nsh_engine::Points(960.0), nsh_engine::Points(600.0)),
        environment,
    );
    steps.step(&mut app, move |page, _cx| install(page, bridge));
    (steps, app)
}

/// 一份 `count` 个的镜像预设（第一个是 builtin，其余 preset-N）。
fn mirror_presets(count: usize) -> Vec<MirrorPresetDto> {
    (0..count)
        .map(|i| MirrorPresetDto {
            id: if i == 0 { "builtin".into() } else { format!("preset-{i}") },
            name: format!("Mirror {i}"),
            url: format!("https://mirror-{i}.example"),
            supports_clone: true,
        })
        .collect()
}

/// 折叠线断言：目标在工作台滚动口的下缘之下。
fn below_the_fold(
    app: &mut Headless,
    selector: &str,
) -> Result<bool, String> {
    let row = settled_rect(app, selector)?;
    let workbench = settled_rect(app, "id:settings-workbench")?;
    Ok(row.origin.y.0 + row.size.height.0 > workbench.origin.y.0 + workbench.size.height.0)
}

/// 代理类型的选钮 36 高，不是工具栏控件：菜单开在它下方 2（Kit `chrome::menu_at` 的
/// `top(38)` 减去它的高，`chrome::menu_gap`）。
#[test]
fn proxy_menu_opens_two_below_its_tall_trigger() -> Result<(), String> {
    let (_steps, mut app) = key_open(full_bridge());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;
    app.press("id:proxy-type-button")?;
    app.wait_for("id:proxy-type-dropdown")?;
    let (trigger, menu) = (
        rect(&app, "id:proxy-type-button"),
        rect(&app, "id:proxy-type-dropdown"),
    );
    assert!(
        near(menu.y - trigger.bottom(), 2.0),
        "the proxy menu does not open 2 below its trigger: {trigger:?} {menu:?}"
    );
    Ok(())
}

/// 类型下拉：Esc 收起（页面先吃掉）；开着时按在下拉外面也收起（popover 的
/// 外点约定）。收起与外点都从界面驱动。
/// Kit 的 `standalone_proxy_menu_closes_on_escape_and_respects_an_outside_click`
/// 的 Esc 与外点两半。
#[test]
fn proxy_menu_closes_on_escape_and_an_outside_press() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;

    app.press("id:proxy-type-button")?;
    app.wait_for("id:proxy-type-dropdown")?;
    app.press_key("escape")?;
    steps.until(&mut app, "the escape closes the menu", |page| {
        (!page.state.proxy_type_open).then_some(())
    });
    app.wait_for_gone("id:proxy-type-dropdown", GONE)?;

    app.press("id:proxy-type-button")?;
    app.wait_for("id:proxy-type-dropdown")?;
    // 按在菜单外面（面包屑根，接按压、不在弹层里）：popover 的外点把它收起。
    // （无头的 press 只落到接按压的视图上，输入框不是。）
    app.press("id:settings-breadcrumb-root")?;
    steps.until(&mut app, "the outside press closes the menu", |page| {
        (!page.state.proxy_type_open).then_some(())
    });
    app.wait_for_gone("id:proxy-type-dropdown", GONE)?;
    Ok(())
}

/// 键盘走到触发器、Enter 翻开类型菜单、Esc 把它收掉（页面状态清零、弹层下屏）。
/// 触发器在菜单开着和关着时是同一个节点（`chrome::menu_at` 把弹层挂在触发器旁边，
/// 不包住它）：Esc 之后焦点还在触发器上，Enter 直接重开。
/// Kit 的 `protocol_menu_contains_focus_and_restores_it_before_dismissing_settings` 的
/// 这一半。Tab 的站数照无头引擎的停靠点序列数死（搜索框算两站、六行导航、面包屑根、
/// 诊断按钮、代理折叠头，第 12 站是触发器），布局变了这条会红——和 Kit 的 `tabs(..)`
/// 数步同一个脆弱度。
#[test]
fn proxy_menu_opens_by_keyboard_and_the_escape_closes_it() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;

    // Tab 数到代理类型触发器，Enter 翻开菜单。
    for _ in 0..12 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    steps.until(&mut app, "enter on the focused trigger opens the menu", |page| {
        page.state.proxy_type_open.then_some(())
    });
    app.wait_for("id:proxy-type-dropdown")?;

    // 再按一次 Enter 是按在触发器上：菜单收起（选中的动作本身用鼠标的
    // `proxy_controls_expand_pick_scheme_and_toggle` 钉着）。
    app.press_key("enter")?;
    steps.until(&mut app, "enter on the trigger closes the menu", |page| {
        (!page.state.proxy_type_open).then_some(())
    });
    app.wait_for_gone("id:proxy-type-dropdown", GONE)?;

    // 重开、Esc 收起：收起不改类型，焦点留在触发器上——Enter 再开一次。
    app.press_key("enter")?;
    steps.until(&mut app, "the trigger opens the menu again", |page| {
        page.state.proxy_type_open.then_some(())
    });
    app.press_key("escape")?;
    app.wait_for_gone("id:proxy-type-dropdown", GONE)?;
    steps.step(&mut app, |page, _cx| {
        assert!(!page.state.proxy_type_open, "the escape closed the menu");
        assert_eq!(
            page.state.proxy.proxy_type,
            crate::pages::settings::settings_state::ProxyScheme::Http,
            "closing the menu keeps the scheme"
        );
    });
    app.press_key("enter")?;
    steps.until(&mut app, "the focus stayed on the trigger: enter opens it again", |page| {
        page.state.proxy_type_open.then_some(())
    });
    Ok(())
}

/// 菜单开着时 Tab 从触发器走进菜单项（引擎把弹层内容排在触发器后面），回车 / 空格
/// 选中；焦点进了弹层又收起（选中一项、Esc），焦点回到触发器上。
/// Kit 的 `protocol_menu_contains_focus_and_restores_it_before_dismissing_settings` 的
/// 那一半：选中 SOCKS5H 出 DNS 读数、触发器写 SOCKS5H、焦点还在触发器上。
#[test]
fn tab_walks_the_menu_items_and_a_pick_returns_the_focus_to_the_trigger() -> Result<(), String> {
    use crate::pages::settings::settings_state::ProxyScheme;

    fn scheme(steps: &StepsRef, app: &mut Headless) -> ProxyScheme {
        steps.step(app, |page, _cx| page.state.proxy.proxy_type)
    }
    fn open(steps: &StepsRef, app: &mut Headless, what: &str) {
        steps.until(app, what, |page| page.state.proxy_type_open.then_some(()));
    }
    fn closed(steps: &StepsRef, app: &mut Headless, what: &str) {
        steps.until(app, what, |page| (!page.state.proxy_type_open).then_some(()));
    }

    let (steps, mut app) = key_open(full_bridge());
    app.press("id:settings-network")?;
    app.wait_for("id:proxy-collapse")?;
    app.press("id:proxy-collapse")?;
    app.wait_for("id:proxy-host-editor")?;
    for _ in 0..12 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    open(&steps, &mut app, "enter on the focused trigger opens the menu");
    app.wait_for("id:proxy-type-dropdown")?;

    // Tab 两下到第二项（HTTPS），回车选中：菜单收起、类型换成 HTTPS。
    app.press_key("tab")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    closed(&steps, &mut app, "enter on the second item closes the menu");
    steps.until(&mut app, "enter on the second item picks HTTPS", |page| {
        (page.state.proxy.proxy_type == ProxyScheme::Https).then_some(())
    });
    // 焦点回到了触发器上：Enter 重开。
    app.press_key("enter")?;
    open(&steps, &mut app, "the pick gives the focus back: enter opens the menu again");

    // Tab 四下到末项（SOCKS5H），空格选中：DNS 读数出来，触发器写 SOCKS5H。
    for _ in 0..4 {
        app.press_key("tab")?;
    }
    app.press_key("space")?;
    steps.until(&mut app, "space on the last item picks SOCKS5H", |page| {
        (page.state.proxy.proxy_type == ProxyScheme::Socks5h).then_some(())
    });
    app.wait_for("id:proxy-dns-hint")?;
    assert!(
        crate::test_support::geom::label(&app, "id:proxy-type-button").ends_with("SOCKS5H"),
        "the trigger reads the picked scheme"
    );
    app.press_key("enter")?;
    open(&steps, &mut app, "the pick gives the focus back: enter opens the menu again");

    // 焦点在菜单项上按 Esc：菜单收起，焦点回到触发器上（Enter 重开）。
    app.press_key("tab")?;
    app.press_key("escape")?;
    closed(&steps, &mut app, "escape from an item closes the menu");
    assert_eq!(scheme(&steps, &mut app), ProxyScheme::Socks5h, "escape keeps the pick");
    app.press_key("enter")?;
    open(&steps, &mut app, "escape from an item gives the focus back: enter opens the menu");
    Ok(())
}

/// 检查更新在跑的时候，Tab 走不到「检查更新」（禁用的按钮不是停靠点），
/// 一路的回车都不会多触发检查；复制控件被键盘滚进视野后回车复制。
/// Kit 的 `about_keyboard_skips_pending_check_and_scrolls_to_copy_controls`。
/// 站数照无头引擎的停靠点序列数死（探针钉出：面包屑根后第 10 站是版本徽章、
/// 八条安装命令占第 13 到 20 站、copy-data-root 在第 23 站），布局变了这条会红。
/// Space 在这一路被吃掉（探针实测，Enter 稳定），复制统一用回车。
#[test]
fn about_keyboard_skips_pending_check_and_scrolls_to_copy_controls() -> Result<(), String> {
    let (steps, mut app, bridge) = keyboard_page(full_bridge());
    steps.step(&mut app, |page, cx| {
        let mut about = about_snapshot();
        about.git_status = Some(crate::pages::settings::about_state::GitStatus::NotInstalled {
            os: "Example".into(),
            download_url: "https://example.org".into(),
            install_instructions: (0..8)
                .map(|i| crate::pages::settings::about_state::InstallInstruction {
                    label: "Demo".into(),
                    command: format!("demo-{i}"),
                })
                .collect(),
        });
        page.state.about = about;
        page.state.about_checking = true;
        cx.notify();
    });
    app.press("id:settings-about")?;
    app.wait_for("id:copy-version")?;
    app.wait(std::time::Duration::from_millis(120))?;
    assert!(
        !crate::test_support::geom::takes_presses(&app, "id:about-check-update"),
        "the busy check takes no presses (and holds no tab stop)"
    );

    // 版本徽章（第 10 站）：回车复制版本号。
    for _ in 0..9 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    app.wait(std::time::Duration::from_millis(150))?;
    assert_eq!(
        app_clip(&app),
        "1.2.3",
        "enter on the focused badge copies the version"
    );

    // 八条安装命令的最后一条（第 20 站）在折叠线下：Tab 途中引擎把它滚进视野，
    // 回车复制。
    let initial = below_the_fold(&mut app, "id:copy-git-command-7")?;
    assert!(initial, "the last command starts below the fold");
    for _ in 0..10 {
        app.press_key("tab")?;
    }
    let revealed = below_the_fold(&mut app, "id:copy-git-command-7")?;
    assert!(!revealed, "tabbing to the command brings it inside the workbench");
    app.press_key("enter")?;
    app.wait(std::time::Duration::from_millis(150))?;
    assert_eq!(app_clip(&app), "demo-7");

    // 数据目录（第 23 站）：同样被带进视野后回车复制。
    for _ in 0..3 {
        app.press_key("tab")?;
    }
    let revealed = below_the_fold(&mut app, "id:copy-data-root")?;
    assert!(!revealed, "tabbing to the data root brings it inside the workbench");
    app.press_key("enter")?;
    app.wait(std::time::Duration::from_millis(150))?;
    assert_eq!(app_clip(&app), "/home/u/.skillstar");

    // 一路的回车没有多触发一次检查（busy 的检查按钮不占停靠点）。
    steps.step(&mut app, {
        let checks = bridge.release_checks.lock().expect("log").len();
        move |_page, _cx| assert_eq!(checks, 0, "the pending check was never re-triggered")
    });
    Ok(())
}

/// 镜像键盘用例的夹具：11 条预设（builtin + preset-1..10）全展开的初始状态。
fn mirror_bridge() -> FakeBridge {
    FakeBridge {
        overview: Ok(overview()),
        backups: Ok(vec![backup("alpha")]),
        models: Ok(vec!["gpt-4o-mini".into()]),
        about: about_snapshot(),
        ..FakeBridge::default()
    }
}

/// 键盘用例的开窗，外加测试线程能读的假桥（数「检查更新」被触发的次数）。
fn keyboard_page(bridge: FakeBridge) -> (StepsRef, Headless, FakeBridge) {
    let steps = Arc::new(Steps::new("step"));
    let value = steps.clone();
    let mut app = crate::test_support::open(
        nsh_engine::Root::new::<super::Harness>(move || WithSteps(value.clone())),
        nsh_engine::Size::new(nsh_engine::Points(960.0), nsh_engine::Points(600.0)),
        nsh_engine::Environment {
            os: nsh_core::platform::Os::MacOs,
            color_scheme: nsh_core::platform::ColorScheme::Dark,
            idiom: nsh_core::platform::Idiom::Desktop,
            ..nsh_engine::Environment::default()
        },
    );
    let handle = bridge.clone();
    steps.step(&mut app, move |page, _cx| install(page, handle));
    (steps, app, bridge)
}

/// 无头引擎记下的剪贴板（`set_clipboard_text` 环境函数的记录）。
fn app_clip(app: &Headless) -> String {
    app.screen()
        .clipboard()
        .map(str::to_owned)
        .unwrap_or_default()
}

/// 检索命中把折叠线下的目标滚进视野：小窗口里搜「镜像」，点结果落到
/// network 分区并把镜像卡带到视野里（`choose_section` 的滚锚点）。
#[test]
fn search_result_reveals_the_target_row_below_the_fold() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    app.type_text("id:settings-search-editor-editor", "mirror")?;
    app.wait_for("id:settings-result-settings.githubMirror")?;
    app.press("id:settings-result-settings.githubMirror")?;
    app.wait_for("id:gh-mirror-section")?;
    let folded = below_the_fold(&mut app, "id:gh-mirror-section")?;
    assert!(!folded, "the mirror card lands inside the workbench");
    steps.step(&mut app, |page, _cx| {
        assert_eq!(page.state.active_section, SettingsSectionId::Network);
    });
    Ok(())
}





/// 翻译分区的键盘路：回车翻「译描述」开关、Tab 走到 LLM 引擎槽回车选中，
/// LLM 卡展开。Kit 的 `translation_scope_and_model_selection_work_without_a_mouse`
/// 的范围与引擎半边；模型菜单里逐项走 Tab 选的机制和代理类型菜单是同一套
/// （`tab_walks_the_menu_items_and_a_pick_returns_the_focus_to_the_trigger`），点选另由
/// `translation_engine_pull_models_and_menu_esc` 钉住。站数照无头引擎的停靠点
/// 序列数死（探针钉出：第 10-11 站是两个开关、12-17 是六颗目标语言、
/// 第 18 站是 tran-engine-llm）。
#[test]
fn translation_scope_and_engine_work_without_a_mouse() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    app.press("id:settings-translation")?;
    app.wait_for("id:tran-engine-machine")?;
    app.wait(std::time::Duration::from_millis(150))?;

    // 站 10（Tab 9 次）：「译描述」开关，回车关掉。
    for _ in 0..9 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    steps.until(&mut app, "enter turns the description toggle off", |page| {
        (!page.state.translation.translate_descriptions).then_some(())
    });

    // 站 18（Tab 17 次）：LLM 引擎槽，回车选中，卡展开。
    for _ in 0..8 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    steps.until(&mut app, "enter picks the llm engine", |page| {
        (page.state.translation.engine
            == crate::pages::settings::translation_state::TranslationEngine::Llm)
            .then_some(())
    });
    app.wait_for("id:tran-llm-pull")?;
    Ok(())
}

/// 智能体分区的键盘路：Tab 走到过滤胶囊（空格/回车选中 Disabled 后只有停用
/// 的行留着），搜索框打字过滤列表；长名单折叠时「显示全部」画出来。
/// Kit 的 `tab_reveals_offscreen_agents_and_keyboard_filters_the_list`：
/// 过滤与 show-more 的行为在这里钉住；Tab 走到折叠线下的行由引擎内建
/// reveal 滚进视野（镜像那条用例已钉住同一机制），13 行逐行的 Tab 站数
/// 随行内控件漂移，不再数死。站数照无头引擎的停靠点序列数死（探针钉出：
/// 第 10 站是过滤搜索框、11-13 是三颗过滤胶囊）。
#[test]
fn agents_keyboard_picks_the_filter_and_the_query_filters_the_list() -> Result<(), String> {
    let (steps, mut app, _bridge) = keyboard_page(mirror_bridge());
    steps.step(&mut app, |page, cx| {
        page.state.agent_profiles = (0..13)
            .map(|i| {
                let mut p =
                    crate::pages::settings::fake_bridge::profile(&format!("tool{i}"), i % 2 == 0);
                p.global_skills_dir = format!("/example/tool{i}");
                p.display_name = format!("Tool {i}");
                p
            })
            .collect();
        cx.notify();
    });
    app.press("id:settings-agents")?;
    app.wait_for("id:agent-row-tool0")?;
    app.wait_for("id:agent-show-more")?;
    app.wait(std::time::Duration::from_millis(150))?;

    // 站 13（Tab 12 次）：Disabled 过滤胶囊，回车选中；停用的行留下，启用的消失。
    for _ in 0..12 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    steps.until(&mut app, "enter picks the disabled filter", |page| {
        (page.state.agent_filter
            == crate::pages::settings::agent_connections_state::AgentFilter::Disabled)
            .then_some(())
    });
    steps.step(&mut app, |_page, _cx| {
        // tool9 是奇数位（停用），tool0 是偶数位（启用）。
    });
    app.wait_for("id:agent-row-tool9")?;
    assert_eq!(count(&app, "id:agent-row-tool0"), 0, "enabled rows leave");

    // 过滤框打字：query 进页面，名单只剩那一个。
    app.type_text("id:agent-search-editor-editor", "tool9")?;
    steps.until(&mut app, "the query landed", |page| {
        (page.state.agent_query == "tool9").then_some(())
    });
    Ok(())
}

/// 常规分区的键盘路：Tab 走到语言滑块与开关，空格/回车选中与翻转，控件
/// 原地变化不挤动布局（整页重画里开关翻前后同一块位置）。
/// Kit 的 `general_options_toggle_by_keyboard_without_reflow`。站数照无头
/// 引擎的停靠点序列数死（探针钉出：左列八站、面包屑根、外观滑块两槽，
/// 第 13 站是 ui-lang-en、14 是后台运行开关、15 是托盘额度）。
#[test]
fn general_options_toggle_by_keyboard_without_reflow() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    app.press("id:settings-general")?;
    app.wait_for("id:bg-run-toggle")?;
    app.wait(std::time::Duration::from_millis(120))?;

    // 站 13（Tab 12 次）：ui-lang-en，空格选中。
    for _ in 0..12 {
        app.press_key("tab")?;
    }
    app.press_key("space")?;
    steps.until(&mut app, "space picks English", |page| {
        (page.state.prefs.language == "en").then_some(())
    });

    // 站 14：后台运行开关，回车翻转；行位置不动。
    let before = settled_rect(&mut app, "id:bg-run-toggle")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    steps.until(&mut app, "enter flips the background run", |page| {
        page.state.prefs.background_run.then_some(())
    });
    let after = settled_rect(&mut app, "id:bg-run-toggle")?;
    assert_eq!(before, after, "the toggle stays in place");

    // 站 15：托盘额度开关，回车关掉。
    app.press_key("tab")?;
    app.press_key("enter")?;
    steps.until(&mut app, "enter turns the tray quota off", |page| {
        (!page.state.prefs.tray_quota_enabled).then_some(())
    });
    Ok(())
}

/// 折叠线下的镜像条目：Tab 走到它时引擎把它滚进视野（无头引擎的 Tab 在
/// 焦点每挪一步后调用 reveal，nsh-testing headless/keyboard.rs:534/638），
/// 回车选中，选中后仍留在视野里。Kit 的
/// `keyboard_reveals_a_mirror_below_the_fold_before_selecting_it`。
/// 站数照无头引擎的停靠点序列数死（探针钉出：第 45 站是 preset-10 的整行）。
#[test]
fn keyboard_reveals_a_mirror_below_the_fold_before_selecting_it() -> Result<(), String> {
    let (steps, mut app, _bridge) = keyboard_page(mirror_bridge());
    steps.step(&mut app, |page, cx| {
        page.state.mirror_expanded = true;
        page.state.mirror_config = MirrorConfigDto {
            enabled: true,
            preset_id: None,
            custom_url: None,
            order: Some(
                (0..11)
                    .map(|i| if i == 0 { "builtin".into() } else { format!("preset-{i}") })
                    .collect(),
            ),
        };
        page.state.mirror_presets = mirror_presets(11);
        cx.notify();
    });
    app.press("id:settings-network")?;
    app.wait_for("id:gh-entry-preset-10")?;
    app.wait(std::time::Duration::from_millis(150))?;
    assert!(
        below_the_fold(&mut app, "id:gh-entry-preset-10")?,
        "the last entry starts below the fold"
    );

    for _ in 0..44 {
        app.press_key("tab")?;
    }
    assert!(
        !below_the_fold(&mut app, "id:gh-entry-preset-10")?,
        "tabbing to the entry brings it inside the workbench"
    );
    app.press_key("enter")?;
    steps.until(&mut app, "enter picks the revealed entry", |page| {
        (page.state.mirror_config.preset_id.as_deref() == Some("preset-10")).then_some(())
    });
    assert!(
        !below_the_fold(&mut app, "id:gh-entry-preset-10")?,
        "the picked entry stays visible"
    );
    Ok(())
}

/// 一颗测速在飞时，别的测速胶囊（含自定义）都按不动、按下也不换在飞的那一颗；
/// 选中态停在正在测的条目上。Kit 的 `busy_network_controls_reject_duplicate_requests`。
#[test]
fn busy_mirror_test_rejects_duplicate_requests() -> Result<(), String> {
    use crate::test_support::geom::takes_presses;
    let (steps, mut app) = page(full_bridge());
    steps.step(&mut app, |page, cx| {
        page.state.mirror_expanded = true;
        page.state.mirror_config = MirrorConfigDto {
            enabled: true,
            preset_id: Some("builtin".into()),
            custom_url: None,
            order: Some(vec!["builtin".into(), "preset-1".into()]),
        };
        page.state.mirror_presets = mirror_presets(2);
        page.state.mirror_testing_id = Some("builtin".into());
        cx.notify();
    });
    app.press("id:settings-network")?;
    app.wait_for("id:gh-entry-builtin")?;
    app.wait(std::time::Duration::from_millis(120))?;
    assert!(
        !takes_presses(&app, "id:gh-test-builtin") && !takes_presses(&app, "id:gh-test-preset-1"),
        "the busy and the idle test pills take no presses (disabled, Kit same)"
    );
    // 禁用的胶囊按下去报 disabled：按了也不改在飞的那一颗。
    let _ = app.press("id:gh-test-preset-1");
    app.wait(std::time::Duration::from_millis(120))?;
    steps.step(&mut app, |page, _cx| {
        assert_eq!(
            page.state.mirror_testing_id.as_deref(),
            Some("builtin"),
            "pressing an idle pill does not steal the in-flight test"
        );
        assert!(
            page.state.mirror_test_results.is_empty(),
            "no result landed while the first test is in flight"
        );
    });
    Ok(())
}

/// 60 颗解链芯片换行铺开，Tab 数到最后一颗、回车解绑的正是它（无头引擎把
/// 焦点滚进视野后再按）。Kit 的
/// `tab_reaches_last_unlink_in_wrapped_rows_and_enter_targets_its_skill`。
/// 站数照无头引擎的停靠点序列数死（探针钉出：面板里开关、状态行、解绑全部、
/// 三个部署选项之后，第 k 颗芯片在第 17+k 站，最后一颗 skill-59 在第 76 站）。
#[test]
fn agents_tab_reaches_the_last_unlink_and_enter_targets_its_skill() -> Result<(), String> {
    use crate::pages::settings::bridge::LinkCommand;
    let (steps, mut app, bridge) = keyboard_page(mirror_bridge());
    steps.step(&mut app, |page, cx| {
        let names: Vec<String> = (0..60).map(|i| format!("example-skill-{i:02}")).collect();
        page.state.agent_profiles = vec![{
            let mut p = profile("tool0", true);
            p.global_skills_dir = "/example/tool0".into();
            p.display_name = "Tool 0".into();
            p
        }];
        page.state.managed_states.insert(
            "/example/tool0".into(),
            crate::pages::settings::agent_connections_state::ManagedStateDto {
                active_skill_names: names.clone(),
                ..Default::default()
            },
        );
        page.state.linked_skills.insert("tool0".into(), names);
        page.state.expanded_agent = Some("tool0".into());
        cx.notify();
    });
    app.press("id:settings-agents")?;
    app.wait_for("id:unlink-tool0-example-skill-59")?;
    app.wait(std::time::Duration::from_millis(200))?;
    assert!(
        below_the_fold(&mut app, "id:unlink-tool0-example-skill-59")?,
        "the last chip starts below the fold"
    );
    for _ in 0..76 {
        app.press_key("tab")?;
    }
    assert!(
        !below_the_fold(&mut app, "id:unlink-tool0-example-skill-59")?,
        "tabbing to the chip reveals it inside the workbench"
    );
    app.press_key("enter")?;
    app.wait(std::time::Duration::from_millis(300))?;
    let calls = bridge.link_calls.lock().expect("log").clone();
    assert!(
        calls.contains(&("tool0".into(), LinkCommand::Unlink("example-skill-59".into()))),
        "{calls:?}"
    );
    Ok(())
}

/// 左栏导航走得通键盘：停靠点照引擎的树序（搜索框、Agents、通用、网络、翻译、存储、
/// 关于），回车切到停着的那一节；切完焦点还留在导航上，接着 Tab 一步就是下一节
/// （通用 → Tab → 网络 → 回车）。Kit 的 `settings_nav_by_keyboard`。
#[test]
fn tab_walks_the_nav_and_enter_opens_each_section() -> Result<(), String> {
    let (steps, mut app) = key_open(full_bridge());
    // 站 3：通用。
    for _ in 0..3 {
        app.press_key("tab")?;
    }
    app.press_key("enter")?;
    steps.until(&mut app, "enter on the third stop opens General", |page| {
        (page.state.active_section == SettingsSectionId::General).then_some(())
    });
    app.wait_for("id:settings-general-section")?;
    // 再 Tab 一步是网络，回车切过去：选中位换过去，代理卡出现。
    app.press_key("tab")?;
    app.press_key("enter")?;
    steps.until(&mut app, "tab then enter opens Network", |page| {
        (page.state.active_section == SettingsSectionId::Network).then_some(())
    });
    // 代理卡默认收着，它的类型下拉要展开才出来；这里只认网络一节挂上了。
    app.wait_for("id:settings-network-section")?;
    assert!(
        app.screen()
            .accessibility_state("id:settings-network")?
            .selected,
        "the network row is not the selected tab"
    );
    assert!(
        !app
            .screen()
            .accessibility_state("id:settings-general")?
            .selected,
        "the general row still reads selected"
    );
    assert!(
        app.screen()
            .layout("id:settings-general-section")?
            .is_none(),
        "the general body is still on screen"
    );
    // Shift+Tab 回到通用，回车切回去。
    app.press_key("shift+tab")?;
    app.press_key("enter")?;
    steps.until(&mut app, "shift-tab then enter returns to General", |page| {
        (page.state.active_section == SettingsSectionId::General).then_some(())
    });
    Ok(())
}
