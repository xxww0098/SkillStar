//! 托盘额度弹出窗的长截图与分享（TSX 侧的 `QuotaShot`）。
//!
//! 两条调用都只做主线程上的 AppKit 工作（`quota_shot.rs`），因此不占 blocking
//! 池：截图是 `run_on_main_thread` 的一次往返，分享是一条等到面板关掉的 oneshot。
//! 平台能力，不是域逻辑——域 crate 一律不参与。

use nsh_core::JsonValue;
use nsh_core::element::__private::JsonMap;
use nsh_core::prelude::*;

/// The tray quota popover's long-screenshot seam (`QuotaShot` in TSX).
#[module]
pub struct QuotaShot;

#[module]
impl QuotaShot {
    /// 长截图与系统分享是否可用（当前只有 macOS 有实现）。纯同步判定，不进
    /// blocking 池；TSX 用它决定是直接提示「暂不支持」还是去截图。
    pub fn supported() -> bool {
        cfg!(target_os = "macos")
    }

    /// 把后台截图窗（`<Window id="quota-shot">`，从不上屏）整块拍成 PNG。调用前 TSX 已把
    /// 它挂起来并等里面的面板撑到整高。解析 `{ dataUri, width, height }`；找不到那一扇或
    /// 平台不支持时 reject。
    pub async fn capture_shot() -> Result<JsonValue, String> {
        let shot = crate::quota_shot::capture_shot().await?;
        let mut map = JsonMap::new();
        map.insert(
            "dataUri".to_owned(),
            JsonValue::String(crate::encode_data_uri("data:image/png;base64,", &shot.png)),
        );
        map.insert("width".to_owned(), JsonValue::from(shot.width));
        map.insert("height".to_owned(), JsonValue::from(shot.height));
        Ok(JsonValue::Object(map))
    }

    /// 用系统分享面板分享一张图（`dataUri` 形如 `data:image/png;base64,…`）。
    /// 面板关掉或用户选定服务后解析：`true` 表示选了服务，`false` 表示直接关掉；
    /// 面板起不来时 reject，由 TSX 退回剪贴板。
    pub async fn share_image(data_uri: String) -> Result<bool, String> {
        let (_, png) = nsh_core::image::decode_data_uri(&data_uri)
            .map_err(|err| format!("invalid image data URI: {err}"))?;
        crate::quota_shot::share_png(png).await
    }
}
