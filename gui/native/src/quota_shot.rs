//! 托盘额度弹出窗的长截图与系统分享（macOS）。
//!
//! 截图拍的是 TSX 侧按需挂起的后台截图窗（`<Window id="quota-shot">`，
//! `gui/src/shell/trayQuotaShotWindow.tsx`）：它从不上屏，窗里是额度面板的截长布局、
//! 账号身份已打码。这里按窗口标题认出它（[`SHOT_WINDOW_TITLE`]）。出图走进程内渲染：
//! 把窗口 `contentView` 的整块 bounds 交给 `cacheDisplayInRect:toBitmapImageRep:` 画进
//! 位图，再编码 PNG。`hide()` 掉的窗口只是 `orderOut`，视图树照常布局与绘制，拍得到；
//! 这条路又不经过窗口服务器，所以面板比屏幕还高也能整张拍下来——窗口服务器合成的那条路
//! （`CGWindowListCreateImageFromArray`）只能拍到屏幕内的那一截。代价是 Core Animation
//! 自己的效果（背景模糊等）不在图里；额度面板挂在 `backdrop="none"` 的透明窗上，本来
//! 就没有背景可模糊。
//!
//! 分享走 `NSSharingServicePicker`，箭头锚在**弹出窗**（在屏的那一扇 `NshPanel`）顶栏最右
//! 那颗分享按钮上。弹出窗是常驻保活窗口，失焦与外点都会收起它，而分享面板是另一个
//! 窗口：分享期间由 TSX 侧的 `trayPopoverPinned` 拦住收起，用户选定服务或关掉面板后
//! 这里经 oneshot 回报，TSX 再放行并收起。
//!
//! 非 macOS 平台两条调用都返回错误，由 TSX 侧提示「暂不支持」。

/// 后台截图窗的标题：TSX 侧 `trayQuotaShotWindow.tsx` 的 `QUOTA_SHOT_WINDOW_TITLE`，
/// 这里靠它从应用的窗口里认出那一扇，两处要对上。无边框窗口的标题不上屏，只是内部记号。
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "only the macOS capture looks the window up by it")
)]
pub(crate) const SHOT_WINDOW_TITLE: &str = "skillstar-quota-long-shot";

/// 一张长截图：PNG 字节与它的像素尺寸。
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "only the macOS capture produces one")
)]
pub(crate) struct LongShot {
    pub(crate) png: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// 非 macOS 平台上的统一拒绝理由。
#[cfg(not(target_os = "macos"))]
const UNSUPPORTED: &str = "long screenshots of the quota popover need macOS";

/// PNG 头（IHDR）里的像素尺寸；不是 PNG 时 `None`。
#[cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, reason = "only the macOS capture reads the size of a picture")
)]
pub(crate) fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 24 || &png[..8] != SIGNATURE || &png[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let height = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    Some((width, height))
}

/// 把后台截图窗整块拍成 PNG。调用方（TSX）先把它挂起来、等面板撑到整高再进这里；
/// 窗口不在屏是常态（分类见 `popover_dismiss.rs`），找不到那一扇才拒绝。
pub(crate) async fn capture_shot() -> Result<LongShot, String> {
    #[cfg(target_os = "macos")]
    {
        let png = nsh_core::prelude::run_on_main_thread(macos::capture)
            .await
            .map_err(|err| err.to_string())??;
        let (width, height) =
            png_size(&png).ok_or_else(|| "the captured picture is not a PNG".to_owned())?;
        Ok(LongShot { png, width, height })
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err(UNSUPPORTED.to_owned())
    }
}

/// 分享面板多久没回报就算没弹出来：委托只在用户选定服务或关掉面板时回调，
/// 面板压根没弹出来时它一声不吭，不能让 TSX 把弹出窗一直钉在分享态。
#[cfg(target_os = "macos")]
const SHARE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);

/// 用系统分享面板分享一张 PNG。面板关掉或用户选定服务后解析：`true` 表示选了
/// 服务，`false` 表示直接关掉；面板起不来（窗口不在屏、委托迟迟不回报）时 reject。
pub(crate) async fn share_png(png: Vec<u8>) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        nsh_core::prelude::run_on_main_thread(move || macos::present_share(png, tx))
            .await
            .map_err(|err| err.to_string())??;
        match tokio::time::timeout(SHARE_TIMEOUT, rx).await {
            Ok(Ok(chosen)) => Ok(chosen),
            Ok(Err(_)) => Ok(false),
            Err(_) => Err("the share sheet did not report back".to_owned()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = png;
        Err(UNSUPPORTED.to_owned())
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::sync::Mutex;

    use super::SHOT_WINDOW_TITLE;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{
        AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    };
    use objc2_app_kit::{
        NSApplication, NSBitmapImageFileType, NSBitmapImageRepPropertyKey, NSImage,
        NSSharingService, NSSharingServicePicker, NSSharingServicePickerDelegate, NSWindow,
    };
    use objc2_foundation::{
        NSArray, NSData, NSDictionary, NSObject, NSObjectProtocol, NSPoint, NSRect, NSRectEdge,
        NSSize,
    };
    use tokio::sync::oneshot;

    /// 分享按钮在面板里的矩形（点）：顶栏 40 高、按钮 26×26 居中、右内边距 12。
    /// 面板宽固定 340（`QUOTA_POPOVER_W`），按钮是顶栏最右那颗。
    const HEADER_H: f64 = 40.0;
    const HEADER_PAD_X: f64 = 12.0;
    const BUTTON: f64 = 26.0;

    /// 正在展示的分享面板与它的委托。AppKit 只弱引用委托，也不保证自己持有
    /// picker，所以主线程上留一份强引用，直到用户选定服务或关掉面板。
    struct Live {
        _picker: Retained<NSSharingServicePicker>,
        _delegate: Retained<ShareDone>,
    }

    thread_local! {
        static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    }

    /// 分享面板的委托：只关心「用户选定了服务还是直接关掉」。
    type DoneSlot = Mutex<Option<oneshot::Sender<bool>>>;

    define_class!(
        // SAFETY: NSObject 没有子类化要求；`ShareDone` 不实现 `Drop`。
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = DoneSlot]
        struct ShareDone;

        impl ShareDone {
            // SAFETY: 签名与 `NSSharingServicePickerDelegate` 的同名可选方法一致。
            #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
            fn did_choose(
                &self,
                _picker: &NSSharingServicePicker,
                service: Option<&NSSharingService>,
            ) {
                let tx = self.ivars().lock().ok().and_then(|mut slot| slot.take());
                if let Some(tx) = tx {
                    // The taker may have timed out; the answer is then moot.
                    tx.send(service.is_some()).ok();
                }
                LIVE.with(|slot| *slot.borrow_mut() = None);
            }
        }

        // SAFETY: `ShareDone` subclasses `NSObject` through `define_class!`, which gives
        // it the reference counting and `isEqual:`/`hash`/`description` behaviour the
        // protocol requires.
        unsafe impl NSObjectProtocol for ShareDone {}

        // SAFETY: the one method it declares for this protocol, `did_choose`, has the
        // signature of the protocol's optional `sharingServicePicker:didChooseSharingService:`.
        unsafe impl NSSharingServicePickerDelegate for ShareDone {}
    );

    impl ShareDone {
        fn new(mtm: MainThreadMarker, tx: oneshot::Sender<bool>) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(Mutex::new(Some(tx)));
            // SAFETY: NSObject 的 `init` 无额外要求。
            unsafe { msg_send![super(this), init] }
        }
    }

    /// 应用的窗口里类名是 `NshPanel` 的那些（弹出窗与后台截图窗都是；窗口分类与
    /// `popover_dismiss.rs` 一致）。
    fn panels(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
        let app = NSApplication::sharedApplication(mtm);
        let windows = app.windows();
        (0..windows.len())
            .filter_map(|idx| {
                let window = windows.objectAtIndex(idx);
                let is_panel = window
                    .class()
                    .name()
                    .to_str()
                    .is_ok_and(|name| name == "NshPanel");
                is_panel.then_some(window)
            })
            .collect()
    }

    /// 后台截图窗：按标题认，不看它在不在屏——它从不显示。
    fn shot_window(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
        panels(mtm)
            .into_iter()
            .find(|window| window.title().to_string() == SHOT_WINDOW_TITLE)
    }

    /// 正在显示的额度弹出窗（后台截图窗除外）：分享面板锚在它上面。
    fn popover_window(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
        panels(mtm)
            .into_iter()
            .find(|window| window.title().to_string() != SHOT_WINDOW_TITLE && window.isVisible())
    }

    /// 主线程上把后台截图窗的内容整块画进位图并编码 PNG。
    pub(super) fn capture() -> Result<Vec<u8>, String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let window = shot_window(mtm).ok_or("the quota shot window is not open")?;
        let view = window
            .contentView()
            .ok_or("the quota shot window has no content")?;
        // 让这一轮布局与图层提交先落地，再画。
        objc2_quartz_core::CATransaction::flush();
        let bounds = view.bounds();
        let rep = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .ok_or("cannot make a bitmap of the popover")?;
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
        let properties = NSDictionary::<NSBitmapImageRepPropertyKey, AnyObject>::new();
        // SAFETY: 空属性字典对 PNG 编码有效。
        let data = unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
        };
        Ok(data.ok_or("cannot encode the picture")?.to_vec())
    }

    /// 主线程上把 `png` 交给分享面板，锚在顶栏最右的分享按钮处。
    pub(super) fn present_share(png: Vec<u8>, tx: oneshot::Sender<bool>) -> Result<(), String> {
        let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
        let window = popover_window(mtm).ok_or("the quota popover is not on screen")?;
        let view = window
            .contentView()
            .ok_or("the popover window has no content")?;
        let data = NSData::with_bytes(&png);
        let image = NSImage::initWithData(NSImage::alloc(), &data)
            .ok_or("cannot read the captured picture")?;
        // SAFETY: 任何 Objective-C 对象都是 `AnyObject`，这里只是向上转成无类型数组元素。
        let items = NSArray::from_retained_slice(&[unsafe {
            Retained::cast_unchecked::<AnyObject>(image)
        }]);
        // SAFETY: `items` 里放的是 `NSImage`，符合 `NSPasteboardWriting`。
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items)
        };
        let delegate = ShareDone::new(mtm, tx);
        picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // AppKit 的视图坐标原点在左下角：把顶栏右上角那颗按钮换算过去。
        let bounds = view.bounds();
        let rect = NSRect::new(
            NSPoint::new(
                bounds.size.width - HEADER_PAD_X - BUTTON,
                bounds.size.height - (HEADER_H - BUTTON) / 2.0 - BUTTON,
            ),
            NSSize::new(BUTTON, BUTTON),
        );
        picker.showRelativeToRect_ofView_preferredEdge(rect, &view, NSRectEdge::MinY);
        LIVE.with(|slot| {
            *slot.borrow_mut() = Some(Live {
                _picker: picker,
                _delegate: delegate,
            })
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::png_size;

    /// 真实 PNG 的 IHDR 尺寸读得出来，截断或非 PNG 的字节读不出来。
    #[test]
    fn png_size_reads_the_ihdr_and_rejects_anything_else() {
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&680u32.to_be_bytes());
        png.extend_from_slice(&1880u32.to_be_bytes());
        png.extend_from_slice(&[8, 6, 0, 0, 0]);
        assert_eq!(png_size(&png), Some((680, 1880)));

        assert_eq!(png_size(&png[..20]), None);
        assert_eq!(png_size(b"not a png at all, just bytes"), None);
        assert_eq!(png_size(&[]), None);
    }
}
