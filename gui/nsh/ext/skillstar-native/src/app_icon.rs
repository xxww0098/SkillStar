//! 不在应用包里运行时的 Dock 图标。
//!
//! macOS 只给 `.app` 包里的程序读 `CFBundleIconFile`，`./dev.sh`、`cargo run`
//! 起的裸可执行文件在 Dock 里是通用的 exec 图标。不在包里时把品牌图设为应用图标；
//! 在应用包里（安装包里的 `SkillStar.app`）就不动，沿用包里的 ICNS。
//!
//! 设的时机在激活策略之后。裸进程一上来是 `Prohibited`，Dock 是在策略切到 `Regular`
//! 那一刻才给它建图标格的，新建的格子不取之前设的图（进程里读回来是品牌图，Dock
//! 画的仍是通用 exec 图）。启动时这一刀是 nsh 的 `run_app` 进去后做的第一件事，外面
//! 插不进去，所以 [`install_when_launched`] 排到主队列上，等它定下策略、事件循环
//! 转起第一圈再设；运行时切回 `Regular` 的几处（[`crate::shell::background`]）是
//! 切完当场再 [`install`] 一次。

use std::path::Path;

use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSImage};
use objc2_foundation::NSData;

/// 系统没给图标时，把品牌图设为 Dock 图标。失败只记日志：图标缺了不影响使用。
pub(crate) fn install() {
    if let Err(error) = supply() {
        eprintln!("Dock icon: {error}");
    }
}

/// 把 [`install`] 排到主线程上，等 nsh 的 `run_app` 定下激活策略之后再跑。
///
/// 主队列由主线程的事件循环排空，而 `run_app` 切策略在进循环之前，所以排上的这一下
/// 一定落在它后面。哪个线程调都行。
pub(crate) fn install_when_launched() {
    dispatch2::DispatchQueue::main().exec_async(install);
}

fn supply() -> anyhow::Result<()> {
    if std::env::current_exe().is_ok_and(|exe| inside_app_bundle(&exe)) {
        return Ok(());
    }
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| anyhow::anyhow!("setting it requires the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    let icon = brand_icon()?;
    // SAFETY: NSApplication 只能在主线程用，`mtm` 证明当前就在主线程上。
    unsafe { app.setApplicationIconImage(Some(&icon)) };
    Ok(())
}

/// 系统只给 `.app` 包里的程序读图标，安装包的布局是
/// `SkillStar.app/Contents/MacOS/skillstar`。
///
/// 不能拿 `applicationIconImage` 是否为空来判断：裸进程里它不是空的，是一张
/// 通用的 exec 图。
fn inside_app_bundle(exe: &Path) -> bool {
    exe.ancestors()
        .skip(1)
        .any(|dir| dir.extension().is_some_and(|ext| ext == "app"))
}

/// 与侧栏、托盘同一张品牌图，安装包的 ICNS 也由它生成。
fn brand_icon() -> anyhow::Result<Retained<NSImage>> {
    NSImage::initWithData(
        NSImage::alloc(),
        &NSData::with_bytes(include_bytes!("../../../assets/brand/skillstar.png")),
    )
    .ok_or_else(|| anyhow::anyhow!("cannot decode the embedded brand icon"))
}

#[cfg(test)]
mod tests {
    use super::{brand_icon, inside_app_bundle};
    use std::path::Path;

    /// `./dev.sh`、`cargo run` 和测试宿主起的都是裸可执行文件；只有安装包里的在包内。
    #[test]
    fn only_the_packaged_app_runs_inside_a_bundle() {
        assert!(!inside_app_bundle(Path::new(
            "/repo/target/debug/skillstar"
        )));
        assert!(!inside_app_bundle(Path::new("/usr/local/bin/skillstar")));
        assert!(inside_app_bundle(Path::new(
            "/Applications/SkillStar.app/Contents/MacOS/skillstar"
        )));
        assert!(inside_app_bundle(Path::new(
            "/private/var/folders/xx/AppTranslocation/1/d/SkillStar.app/Contents/MacOS/skillstar"
        )));
    }

    /// 解不开时 Dock 只是没有图标，不报错，所以钉住 AppKit 解得开这张图。
    #[test]
    fn appkit_decodes_the_embedded_brand_icon() {
        let icon = brand_icon().expect("the embedded brand icon decodes");
        let size = icon.size();
        assert!(size.width > 0. && size.height > 0.);
    }
}
