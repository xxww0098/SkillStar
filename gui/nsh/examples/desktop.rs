//! 起整份桌面界面，给隔离实例的真机验证用（产品入口在仓库根 `src/main.rs`）：
//!
//! ```sh
//! SKILLSTAR_DATA_DIR=/tmp/skillstar-nsh cargo run -p ss-gui-nsh --example desktop
//! ```
//!
//! 数据目录指向临时目录，和正在运行的 SkillStar 互不相干；单实例锁也在那个
//! 目录下，所以能并存。
//!
//! 交给壳的是产品版本：仓库根 `Cargo.toml` 里 `ss-bin` 的 `[package] version`。
//! 这个 crate 自己的版本号是 workspace 里的占位，拿它当产品版本，「关于」页和
//! 升级检查会拿它去比新旧，每次都报有新版本。

/// 仓库根的 manifest。
const ROOT_MANIFEST: &str = include_str!("../../../Cargo.toml");

fn main() {
    if let Err(error) = ss_gui_nsh::run(product_version(ROOT_MANIFEST)) {
        eprintln!("SkillStar GUI: {error:#}");
        std::process::exit(1);
    }
}

/// manifest 的 `[package]` 段里的 `version`。读不到时是空串：壳当它没有版本，
/// 比报一个错的版本好。
const fn product_version(manifest: &str) -> &str {
    let Some(rest) = after(manifest, "[package]\n") else {
        return "";
    };
    let section = match find(rest, "\n[") {
        Some(end) => rest.split_at(end).0,
        None => rest,
    };
    let Some(version) = after(section, "\nversion = \"") else {
        return "";
    };
    match find(version, "\"") {
        Some(end) => version.split_at(end).0,
        None => "",
    }
}

/// `text` 里 `marker` 后面的部分。
const fn after<'text>(text: &'text str, marker: &str) -> Option<&'text str> {
    match find(text, marker) {
        Some(at) => Some(text.split_at(at + marker.len()).1),
        None => None,
    }
}

/// `needle` 在 `text` 里第一次出现的位置（`str::find` 在常量函数里用不了）。
const fn find(text: &str, needle: &str) -> Option<usize> {
    let (text, needle) = (text.as_bytes(), needle.as_bytes());
    let mut at = 0;
    while at + needle.len() <= text.len() {
        let mut same = true;
        let mut offset = 0;
        while offset < needle.len() {
            if text[at + offset] != needle[offset] {
                same = false;
            }
            offset += 1;
        }
        if same {
            return Some(at);
        }
        at += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::product_version;

    /// 产品版本读的是根 manifest 的 `[package] version`，不是后面 `[workspace.package]`
    /// 里的占位。版本号跟着发版变，这里不写死数字（发版只改根清单一处）：钉的是
    /// 根清单读得出 `[package]` 那一段的版本，而且不是占位的那个。
    #[test]
    fn the_product_version_is_the_root_package_version() {
        let manifest = "[package]\nname = \"ss-bin\"\n# a note\nversion = \"0.3.4\"\n\
            edition.workspace = true\n\n[workspace.package]\nversion = \"0.0.0\"\n";
        assert_eq!(product_version(manifest), "0.3.4");
        let product = product_version(super::ROOT_MANIFEST);
        let placeholder = super::after(super::ROOT_MANIFEST, "[workspace.package]\n")
            .map(|rest| match super::find(rest, "\n[") {
                Some(end) => &rest[..end],
                None => rest,
            })
            .unwrap_or("");
        assert!(!product.is_empty(), "the root manifest has no [package] version");
        assert_ne!(
            product,
            product_version(&format!("[package]\n{placeholder}")),
            "the root package declares its own version, not the workspace placeholder"
        );
    }

    /// 读不到版本就给空串，不乱取别的段里的版本。
    #[test]
    fn a_manifest_without_a_package_version_gives_no_version() {
        assert_eq!(product_version(""), "");
        assert_eq!(
            product_version("[workspace.package]\nversion = \"0.0.0\"\n"),
            ""
        );
        assert_eq!(product_version("[package]\nname = \"ss-bin\"\nversion = \"0.3.4"), "");
    }
}
