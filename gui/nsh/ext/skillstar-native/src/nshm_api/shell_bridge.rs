//! Bridge between the TSX shell/windows and the mounted Rust `PageHost`s
//! (`NativeHostRoot` and host surface wrappers).
//!
//! All `Cx<P>` reactive signal reads/writes run inside the engine's reactive
//! runtime (`#[component]` bodies, effects, or `ModuleCx` ops).

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::{
    geometry::{Bounds, px},
    prelude::*,
};
use serde_json::json;

use crate::{
    chrome::reorder,
    desktop_shell::{self, WindowProgress},
    dialog,
    events::{self, ShellEvent, ToastRequest},
    gui_prefs::GuiPrefs,
    i18n::{self, Locale},
    layout,
    nav::PageId,
    notice_band_view::NoticeBandView,
    page::Cx,
    pages,
    shell::{Modal, PageHost, PageSlot, signals},
    theme,
};

/// Register `ShellBridge` and all exported `#[component]` surfaces.
pub fn register(registry: &mut Registry) {
    registry
        .module::<ShellBridge>()
        .register::<NativeHostRoot>()
        .register::<PageSurface>()
        .register::<PageLayerSurface>()
        .register::<AccountsRailSurface>()
        .register::<GitHubEntrySurface>()
        .register::<SettingsSurface>()
        .register::<QuotaPopoverSurface>()
        .register::<NoticeBandSurface>()
        .register::<CornerCardsSurface>()
        .register::<ConfirmDialogSurface>();
}

#[derive(Default)]
struct MountedState {
    pages: Vec<PageSlot>,
    settings: Option<Rc<dyn PageHost>>,
    band: Option<Cx<NoticeBandView>>,
    active: Option<PageId>,
    settings_active: Option<bool>,
    locale_synced: Option<Locale>,
    synced: Option<(Locale, GuiPrefs)>,
    band_yielding: Option<bool>,
    inbox: Vec<ShellEvent>,
    notices: Vec<ToastRequest>,
    event_sub: Option<usize>,
    notice_sub: Option<usize>,
    dirty: Option<Signal<u32>>,
    last_bar_height: f32,
    last_rail_width: f32,
    last_sync_snapshot: String,
}

thread_local! {
    static STATE: RefCell<MountedState> = RefCell::new(MountedState {
        last_bar_height: layout::TOOLBAR_H,
        last_rail_width: layout::RAIL_W,
        ..MountedState::default()
    });
}

fn find_page(page_id: &str) -> Option<Rc<dyn PageHost>> {
    let target = PageId::from_id(page_id)?;
    STATE.with(|s| {
        s.borrow()
            .pages
            .iter()
            .find(|slot| slot.id == target)
            .map(|slot| slot.host.clone())
    })
}

fn bump_dirty() {
    let sig = STATE.with(|s| s.borrow().dirty);
    if let Some(sig) = sig {
        sig.update(|v| *v = v.wrapping_add(1));
    }
}

fn ensure_mounted_in_runtime(warmup_accounts: bool) {
    let already = STATE.with(|s| !s.borrow().pages.is_empty());
    if already {
        return;
    }
    let band = Cx::live(NoticeBandView::new());
    let page_slots = pages::hosts(warmup_accounts);
    let settings = pages::settings();
    let dirty = signal(0u32);

    let event_sub = events::subscribe_shell_event(Rc::new(|event: &ShellEvent| {
        STATE.with(|s| s.borrow_mut().inbox.push(event.clone()));
        bump_dirty();
    }));
    let notice_sub = events::subscribe_notify(Rc::new(|request: &ToastRequest| {
        STATE.with(|s| s.borrow_mut().notices.push(request.clone()));
        bump_dirty();
    }));

    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.pages = page_slots;
        st.settings = settings;
        st.band = Some(band);
        st.dirty = Some(dirty);
        st.event_sub = Some(event_sub);
        st.notice_sub = Some(notice_sub);
    });
}

fn sync_state_in_runtime(
    current_page: &str,
    settings_open: bool,
    locale_raw: &str,
    prefs_json: &str,
    band_hidden: bool,
    rail_width: f32,
) -> String {
    crate::motion::refresh();
    let locale = i18n::normalize_locale(locale_raw);
    let prefs = super::runtime::parse_prefs_json(prefs_json).unwrap_or_default();
    let current = PageId::from_id(current_page).unwrap_or(PageId::MySkills);
    STATE.with(|s| s.borrow_mut().last_rail_width = rail_width);

    let (
        inbox,
        notices,
        pages_clone,
        settings_clone,
        band_clone,
        prev_active,
        prev_settings_active,
        prev_locale,
        prev_synced,
        prev_yielding,
    ) = STATE.with(|s| {
        let mut st = s.borrow_mut();
        (
            std::mem::take(&mut st.inbox),
            std::mem::take(&mut st.notices),
            st.pages
                .iter()
                .map(|p| (p.id, p.host.clone()))
                .collect::<Vec<_>>(),
            st.settings.clone(),
            st.band.clone(),
            st.active,
            st.settings_active,
            st.locale_synced,
            st.synced.clone(),
            st.band_yielding,
        )
    });

    let mut emitted_events = Vec::new();
    for ev in &inbox {
        if let ShellEvent::DismissNotice(key) = ev
            && let Some(band) = &band_clone
        {
            band.with(|b, cx| b.dismiss_key(key, cx));
        }
        let val = event_to_json(ev);
        if val.get("kind").and_then(|v| v.as_str()) != Some("noop") {
            emitted_events.push(val);
        }
    }
    if let Some(band) = &band_clone {
        for notice in &notices {
            band.with(|b, cx| b.display(notice, cx));
        }
    }

    let visible = if settings_open { None } else { Some(current) };
    // Initialise every host once. Later transitions only affect the two
    // participants: set_active can rebuild an entire card grid.
    let initial = prev_settings_active.is_none();
    if initial || prev_active != visible {
        for (id, host) in &pages_clone {
            if initial || prev_active == Some(*id) || visible == Some(*id) {
                host.set_active(visible == Some(*id));
            }
        }
    }
    if prev_settings_active != Some(settings_open)
        && let Some(settings) = &settings_clone
    {
        settings.set_active(settings_open);
    }
    if prev_locale != Some(locale) {
        for (_, host) in &pages_clone {
            host.sync_locale(locale);
        }
    }
    if prev_synced.as_ref() != Some(&(locale, prefs.clone())) {
        if let Some(settings) = &settings_clone {
            settings.sync_locale(locale);
            settings.prefs_changed(&prefs);
        }
        if let Some(band) = &band_clone {
            band.with(|b, cx| {
                b.locale = locale;
                b.mode = theme::mode().get();
                cx.notify();
            });
        }
    }
    if prev_yielding != Some(band_hidden)
        && let Some(band) = &band_clone
    {
        band.with(|b, cx| b.hidden(cx));
    }

    STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.active = visible;
        st.settings_active = Some(settings_open);
        st.locale_synced = Some(locale);
        st.synced = Some((locale, prefs));
        st.band_yielding = Some(band_hidden);
    });

    let bar_height = pages_clone
        .iter()
        .find(|(id, _)| *id == current)
        .map(|(_, h)| h.bar_height())
        .filter(|h| *h > 0.0)
        .unwrap_or(layout::TOOLBAR_H);
    STATE.with(|s| s.borrow_mut().last_bar_height = bar_height);
    // Native pane overlays and the sky read the same geometry as the TSX workspace.
    signals::publish(signals::Current(Some(current)));
    signals::publish(signals::Rail(rail_width));
    signals::publish(signals::BarHeight(bar_height));

    let modal_window = dialog::is_open() || pages_clone
        .iter()
        .any(|(_, h)| h.modal() == Modal::Window);
    let modal_pane = pages_clone.iter().any(|(_, h)| h.modal() == Modal::Pane);
    let modal_kind = if modal_window {
        "window"
    } else if modal_pane {
        "pane"
    } else {
        "none"
    };

    let mut all_jobs = Vec::new();
    let mut unmeasured = false;
    let mut quota_rows = 0usize;
    for (_, host) in &pages_clone {
        all_jobs.extend(host.jobs());
        unmeasured |= host.unmeasured_work();
        quota_rows += host.quota_rows();
    }
    let cancellable = desktop_shell::active_cancellable_jobs(&all_jobs);
    let cancellable_owned: Vec<desktop_shell::Job> = cancellable.into_iter().cloned().collect();
    let window_progress = desktop_shell::compute_window_progress(&all_jobs)
        .or_else(|| unmeasured.then_some(WindowProgress::Indeterminate))
        .map(|p| match p {
            WindowProgress::Indeterminate => json!({ "state": "indeterminate" }),
            WindowProgress::Normal { value } => json!({ "state": "normal", "value": value }),
        });

    let quit_copy = desktop_shell::quit_confirm_copy(&cancellable_owned, locale.tag());
    let restart_copy = desktop_shell::restart_confirm_copy(&cancellable_owned, locale.tag());

    json!({
        "barHeight": bar_height,
        "modalKind": modal_kind,
        "hasCancellableJobs": !cancellable_owned.is_empty(),
        "cancellableJobTitles": cancellable_owned.iter().map(|j| j.title.clone()).collect::<Vec<_>>(),
        "windowProgress": window_progress,
        "quotaRows": quota_rows,
        "events": emitted_events,
        "quitConfirmCopy": {
            "title": quit_copy.title,
            "body": quit_copy.body,
            "okText": quit_copy.ok_text,
        },
        "restartConfirmCopy": {
            "title": restart_copy.title,
            "body": restart_copy.body,
            "okText": restart_copy.ok_text,
        },
    })
    .to_string()
}

fn event_to_json(event: &ShellEvent) -> serde_json::Value {
    match event {
        ShellEvent::SelectPage(page) => json!({ "kind": "selectPage", "page": page.id() }),
        ShellEvent::RequestThemeMode(mode) => json!({
            "kind": "requestThemeMode",
            "mode": if mode.is_light() { "paper" } else { "current" },
        }),
        ShellEvent::PrefsChanged(prefs) => json!({
            "kind": "prefsChanged",
            "prefs": {
                "language": prefs.language,
                "backgroundStyle": prefs.background_style,
                "backgroundRun": prefs.background_run,
                "trayQuotaEnabled": prefs.tray_quota_enabled,
                "dockIcon": prefs.dock_icon,
            }
        }),
        ShellEvent::RestartForUpdate => json!({ "kind": "restartForUpdate" }),
        ShellEvent::RequestImportSource(_) | ShellEvent::RequestChannelsScope => {
            json!({ "kind": "selectPage", "page": PageId::MySkills.id() })
        }
        ShellEvent::DismissNotice(key) => json!({ "kind": "dismissNotice", "key": key }),
        ShellEvent::SkillsChanged => json!({ "kind": "skillsChanged" }),
        ShellEvent::AgentsChanged => json!({ "kind": "agentsChanged" }),
        _ => json!({ "kind": "noop" }),
    }
}

/// Bridge commands from the TSX shell to the mounted Rust page hosts.
/// All methods touching `Cx<P>` reactive state run as `ModuleCx` ops inside
/// the engine's reactive runtime.
#[module]
pub struct ShellBridge;

#[module]
impl ShellBridge {
    /// Forward a key chord or Escape to modal/current/other Rust pages or settings.
    pub fn dispatch_page_key(
        current_page: String,
        settings_open: bool,
        key: String,
        shift: bool,
        _cx: &mut ModuleCx,
    ) -> bool {
        if key == "escape" && reorder::cancel_drag() {
            return true;
        }
        let current = PageId::from_id(&current_page).unwrap_or(PageId::MySkills);
        let (pages_clone, settings_clone) = STATE.with(|s| {
            let st = s.borrow();
            (
                st.pages
                    .iter()
                    .map(|p| (p.id, p.host.clone()))
                    .collect::<Vec<_>>(),
                st.settings.clone(),
            )
        });

        if settings_open && (key != "u" || !shift) {
            return if key == "escape" {
                settings_clone.is_some_and(|settings| settings.key(&key, shift))
            } else {
                matches!(key.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "," | "b" | "f")
            };
        }
        let mut modal_open = false;
        for (_, host) in &pages_clone {
            if host.modal() != Modal::None {
                modal_open = true;
                if key == "escape" {
                    let _handled = host.key(&key, shift);
                }
            }
        }
        if modal_open {
            return matches!(
                key.as_str(),
                "escape" | "1" | "2" | "3" | "4" | "5" | "6" | "," | "b" | "l" | "u" | "f"
            );
        }
        if let Some((_, host)) = pages_clone.iter().find(|(id, _)| *id == current)
            && host.key(&key, shift)
        {
            return true;
        }
        for (id, host) in &pages_clone {
            if *id != current && host.key(&key, shift) {
                return true;
            }
        }
        false
    }

    /// Focus the search box of the given page.
    pub fn focus_page_search(page_id: String, _cx: &mut ModuleCx) {
        if let Some(host) = find_page(&page_id) {
            host.focus_search();
        }
    }

    /// Focus the search box inside the Settings dialog.
    pub fn focus_settings_search(_cx: &mut ModuleCx) {
        STATE.with(|s| {
            if let Some(settings) = &s.borrow().settings {
                settings.focus_search();
            }
        });
    }

    /// Switch the Settings dialog directly to the About section.
    pub fn show_settings_about(_cx: &mut ModuleCx) {
        STATE.with(|s| {
            if let Some(settings) = &s.borrow().settings {
                settings.show_about();
            }
        });
    }

    /// Dismiss open popovers across all pages.
    pub fn dismiss_all_popovers(_cx: &mut ModuleCx) {
        let pages_clone = STATE.with(|s| {
            s.borrow()
                .pages
                .iter()
                .map(|p| p.host.clone())
                .collect::<Vec<_>>()
        });
        for host in pages_clone {
            host.dismiss_popovers();
        }
    }

    /// Cancel all cancellable background jobs across all pages.
    pub fn cancel_all_jobs(_cx: &mut ModuleCx) {
        let pages_clone = STATE.with(|s| {
            s.borrow()
                .pages
                .iter()
                .map(|p| p.host.clone())
                .collect::<Vec<_>>()
        });
        for host in pages_clone {
            host.cancel_jobs();
        }
    }

    /// Notify all pages before the app exits (e.g. abort pending OAuth logins).
    pub fn will_exit_all(_cx: &mut ModuleCx) {
        let pages_clone = STATE.with(|s| {
            s.borrow()
                .pages
                .iter()
                .map(|p| p.host.clone())
                .collect::<Vec<_>>()
        });
        for host in pages_clone {
            host.will_exit();
        }
    }

    /// Trigger a full quota refresh on the accounts page.
    pub fn refresh_all_quotas(_cx: &mut ModuleCx) {
        let pages_clone = STATE.with(|s| {
            s.borrow()
                .pages
                .iter()
                .map(|p| p.host.clone())
                .collect::<Vec<_>>()
        });
        for host in pages_clone {
            host.refresh_quotas();
        }
    }

    /// Prepare the Accounts quota popover panel and return its size and screen placement JSON.
    pub fn prepare_quota_window(
        tray_x: f64,
        tray_y: f64,
        tray_w: f64,
        tray_h: f64,
        has_bounds: bool,
        _cx: &mut ModuleCx,
    ) -> String {
        let Some(host) = find_page(PageId::Accounts.id()) else {
            return json!({ "ready": false }).to_string();
        };
        if host.quota_share_active() {
            return json!({ "ready": false, "shareActive": true }).to_string();
        }
        let Some(size) = host.quota_window_size() else {
            return json!({ "ready": false }).to_string();
        };
        let bounds = has_bounds.then(|| {
            Bounds::new(
                nsh_core::geometry::point(px(tray_x as f32), px(tray_y as f32)),
                nsh_core::geometry::size(px(tray_w as f32), px(tray_h as f32)),
            )
        });
        let placement = host.quota_window_placement(bounds);
        host.open_quota_window();
        json!({
            "ready": true,
            "shareActive": false,
            "width": size.width.0,
            "maxHeight": size.height.0,
            "originX": placement.origin.x.0,
            "originY": placement.origin.y.0,
            "hasBottom": placement.bottom.is_some(),
            "bottomY": placement.bottom.map(|b| b.0).unwrap_or(0.0),
        })
        .to_string()
    }

    /// Toggle the in-page quota popover overlay.
    pub fn toggle_in_page_quota(_cx: &mut ModuleCx) {
        if let Some(host) = find_page(PageId::Accounts.id()) {
            host.toggle_quota_popover();
        }
    }

    /// Return whether the in-page quota popover is open.
    pub fn quota_open_in_page(_cx: &mut ModuleCx) -> bool {
        find_page(PageId::Accounts.id()).is_some_and(|h| h.quota_open())
    }

    /// Return whether a quota long-screenshot share flow is active.
    pub fn quota_share_active(_cx: &mut ModuleCx) -> bool {
        find_page(PageId::Accounts.id()).is_some_and(|h| h.quota_share_active())
    }

    /// Check whether a confirmation dialog is currently open.
    pub fn confirm_dialog_open(_cx: &mut ModuleCx) -> bool {
        dialog::is_open()
    }

    /// Close any open confirmation dialog.
    pub fn close_confirm_dialog(_cx: &mut ModuleCx) {
        dialog::close();
    }

    /// Stage a downloaded application update and prepare restart via the installer script.
    pub async fn request_update_restart() -> Result<bool, String> {
        let installer = STATE.with(|s| {
            s.borrow()
                .settings
                .as_ref()
                .and_then(|settings| settings.update_installer())
        });
        let Some(installer) = installer else {
            return Ok(false);
        };
        let current = crate::runtime_boot::product_version().to_owned();
        let outcome =
            nsh_core::prelude::blocking(move || installer.prepare_restart(&current)).await;
        match outcome {
            Ok(Ok(())) => Ok(true),
            Ok(Err(err)) => Err(err),
            Err(err) => Err(err.to_string()),
        }
    }
}

/// Props of [`NativeHostRoot`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct NativeHostRootProps {
    /// Whether to warm up stale account quotas shortly after initial load.
    pub warmup_accounts: Prop<bool>,
    /// Active page identifier (`my_skills`, `marketplace`, ...).
    pub current_page: Prop<SharedString>,
    /// Whether the Settings modal is open.
    pub settings_open: Prop<bool>,
    /// Active locale tag (`"zh-CN"` / `"en"`).
    pub locale: Prop<SharedString>,
    /// Serialized `GuiPrefs` JSON payload.
    pub prefs_json: Prop<SharedString>,
    /// Whether the workspace notice band should yield to a modal.
    pub band_hidden: Prop<bool>,
    /// Current sidebar width in logical points.
    pub rail_width: Prop<f64>,
}

/// Events emitted by [`NativeHostRoot`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum NativeHostRootEvent {
    /// A second launch asked the current process to show its main window.
    Reopen {},
    /// Reactive sync snapshot JSON emitted whenever shell or page state changes.
    Sync {
        /// JSON snapshot matching TSX `SyncSnapshot`.
        snapshot: String,
    },
}

/// Invisible lifecycle anchor mounted inside the TSX `<Shell />` root.
/// Initializes the persistent Rust `PageHost`s under the real reactive runtime
/// and pushes reactive sync snapshots back to TSX via `onSync`.
#[component]
pub fn NativeHostRoot(
    props: NativeHostRootProps,
    cx: Scope<NativeHostRootEvent>,
) -> impl IntoElement {
    ensure_mounted_in_runtime(props.warmup_accounts.get_untracked());
    if let Some(request) = crate::runtime_boot::reopen_request() {
        spawn(crate::single_instance::watch(request.to_path_buf(), move || {
            cx.emit(NativeHostRootEvent::Reopen {});
        }));
    }
    let current_page = props.current_page;
    let settings_open = props.settings_open;
    let locale = props.locale;
    let prefs_json = props.prefs_json;
    let band_hidden = props.band_hidden;
    let rail_width = props.rail_width;
    let page_changes: Vec<Option<Signal<u32>>> = STATE.with(|s| {
        s.borrow()
            .pages
            .iter()
            .map(|slot| slot.host.changes())
            .collect()
    });
    let settings_changes = STATE.with(|s| {
        s.borrow()
            .settings
            .as_ref()
            .and_then(|settings| settings.changes())
    });
    let dirty = STATE.with(|s| s.borrow().dirty);

    effect(move || {
        let _ = (
            current_page.get(),
            settings_open.get(),
            locale.get(),
            prefs_json.get(),
            band_hidden.get(),
            rail_width.get(),
        );
        if let Some(d) = dirty {
            let _ = d.get();
        }
        for sig in page_changes.iter().flatten() {
            let _ = sig.get();
        }
        if let Some(sig) = settings_changes {
            let _ = sig.get();
        }
        let _ = dialog::opened().get();
        let _ = theme::mode().get();

        let snapshot = untracked(|| {
            sync_state_in_runtime(
                current_page.get_untracked().as_ref(),
                settings_open.get_untracked(),
                locale.get_untracked().as_ref(),
                prefs_json.get_untracked().as_ref(),
                band_hidden.get_untracked(),
                rail_width.get_untracked() as f32,
            )
        });
        let changed = STATE.with(|s| {
            let mut st = s.borrow_mut();
            if st.last_sync_snapshot == snapshot {
                false
            } else {
                st.last_sync_snapshot = snapshot.clone();
                true
            }
        });
        if changed {
            cx.emit(NativeHostRootEvent::Sync { snapshot });
        }
    });

    view()
        .w(px(0.0))
        .h(px(0.0))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
}

/// Build the positioned overlay host for the floating notice band above modals.
fn band_above_element() -> AnyElement {
    let (band, bar_h, rail_w) = STATE.with(|s| {
        let st = s.borrow();
        (st.band.clone(), st.last_bar_height, st.last_rail_width)
    });
    let mut frame = view()
        .absolute()
        .top(px(layout::SHELL_GAP + bar_h - layout::TOOLBAR_H))
        .left(px(2.0 * layout::SHELL_GAP + rail_w))
        .right(px(layout::SHELL_GAP))
        .pointer_events(PointerEvents::BoxNone);
    if let Some(band) = band {
        frame = frame.child(band.view(crate::notice_band_view::band));
    }
    view()
        .test_id("notice-band-above-host")
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::BoxNone)
        .child(frame)
        .into_element()
}

/// Props of [`PageSurface`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct PageSurfaceProps {
    /// Page identifier (`my_skills`, `marketplace`, `skill_cards`, `projects`, `mcp`, `accounts`, `publisher_detail`).
    pub page_id: Prop<SharedString>,
}

/// Mounted native view for a Rust `PageHost`.
#[component]
pub fn PageSurface(props: PageSurfaceProps) -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    let id = props.page_id.get_untracked();
    find_page(id.as_ref())
        .map(|host| host.view())
        .unwrap_or_else(|| view().into_element())
}

/// Props of [`PageLayerSurface`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct PageLayerSurfaceProps {
    /// Page identifier owning the overlay layer.
    pub page_id: Prop<SharedString>,
}

/// Mounted modal/overlay layer for a Rust `PageHost`.
#[component]
pub fn PageLayerSurface(props: PageLayerSurfaceProps) -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    let id = props.page_id.get_untracked();
    find_page(id.as_ref())
        .map(|host| {
            if host.notice_above_dialog() {
                host.layer_view_above(band_above_element())
            } else {
                host.layer_view()
            }
        })
        .unwrap_or_else(|| view().into_element())
}

/// Props of [`AccountsRailSurface`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct AccountsRailSurfaceProps {
    /// Whether the sidebar is collapsed.
    pub collapsed: Prop<bool>,
}

/// Accounts provider menu rendered inside the TSX sidebar's scrolling slot.
#[component]
pub fn AccountsRailSurface(props: AccountsRailSurfaceProps) -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    let collapsed = props.collapsed;
    dynamic(move || {
        let _dirty = STATE.with(|s| s.borrow().dirty.map(|sig| sig.get()));
        find_page(PageId::Accounts.id())
            .and_then(|host| {
                // rail() reads a snapshot, so account changes must invalidate it
                // even when no shell prop or navigation state has changed.
                if let Some(changes) = host.changes() {
                    let _ = changes.get();
                }
                host.rail(collapsed.get())
            })
            .unwrap_or_else(|| view().into_element())
    })
}

/// Props of [`GitHubEntrySurface`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct GitHubEntrySurfaceProps {
    /// Whether the sidebar is collapsed.
    pub collapsed: Prop<bool>,
}

/// Bottom sidebar GitHub login entry provided by the My Skills host.
#[component]
pub fn GitHubEntrySurface(props: GitHubEntrySurfaceProps) -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    let collapsed = props.collapsed;
    dynamic(move || {
        let _dirty = STATE.with(|s| s.borrow().dirty.map(|sig| sig.get()));
        STATE
            .with(|s| {
                s.borrow()
                    .pages
                    .iter()
                    .find_map(|slot| {
                        let entry = slot.host.sidebar_entry(collapsed.get())?;
                        if let Some(changes) = slot.host.changes() {
                            let _ = changes.get();
                        }
                        Some(entry)
                    })
            })
            .unwrap_or_else(|| view().into_element())
    })
}

/// Settings page content mounted inside the TSX settings modal.
#[component]
pub fn SettingsSurface() -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    STATE
        .with(|s| s.borrow().settings.as_ref().map(|h| h.view()))
        .unwrap_or_else(|| view().into_element())
}

/// Accounts quota popover panel rendered inside the tray popup window.
#[component]
pub fn QuotaPopoverSurface() -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    find_page(PageId::Accounts.id())
        .map(|host| host.quota_window())
        .unwrap_or_else(|| view().into_element())
}

/// Global toast/notice band mounted in the TSX workspace or above modals.
#[component]
pub fn NoticeBandSurface() -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    STATE
        .with(|s| s.borrow().band.clone())
        .map(|band| band.view(crate::notice_band_view::band))
        .unwrap_or_else(|| view().into_element())
}

/// Floating corner task cards aggregated from all mounted pages.
#[component]
pub fn CornerCardsSurface() -> impl IntoElement {
    ensure_mounted_in_runtime(false);
    dynamic(|| {
        let _dirty = STATE.with(|s| s.borrow().dirty.map(|sig| sig.get()));
        let cards: Vec<AnyElement> = STATE.with(|s| {
            s.borrow()
                .pages
                .iter()
                .flat_map(|slot| slot.host.corner_cards())
                .collect()
        });
        if cards.is_empty() {
            return view().into_element();
        }
        view()
            .test_id("job-band")
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(320.0))
            .pointer_events(PointerEvents::BoxNone)
            .children(cards)
            .into_element()
    })
}

/// Props of [`ConfirmDialogSurface`].
#[derive(Debug, Clone, PartialEq, Props)]
pub struct ConfirmDialogSurfaceProps {
    /// Active UI locale tag (`"zh-CN"` / `"en"`).
    pub locale: Prop<SharedString>,
}

/// Global confirmation dialog layer backed by `crate::dialog::layer`.
#[component]
pub fn ConfirmDialogSurface(props: ConfirmDialogSurfaceProps) -> impl IntoElement {
    let locale = props.locale;
    dialog::layer(move || i18n::normalize_locale(locale.get().as_ref()))
}
