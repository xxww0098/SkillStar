//! Link flags and Windows resources for the product binary only.
//!
//! 1. macOS: the debug link of `skillstar` prints `ld: __eh_frame section too
//!    large (max 16MB)` because its own unwind tables outgrow ld64's compact
//!    unwind encoding. The cure is `-Wl,-no_compact_unwind`, scoped to the
//!    product binary so test binaries keep working stack unwinding (docs/errors.md,
//!    2026-10-09 and 2026-11-15).
//! 2. Windows: Clap derive subcommands (`ChannelAdminCommand`,
//!    `ChannelSubscriptionCommand`, `mcp_args.rs`, and `#[derive(Args)]`
//!    structs) are split to keep the peak debug `augment_subcommands` chain
//!    (~475 KiB) well inside Windows' default 1 MiB stack, guarded by
//!    `ss_app::cli::mode_tests::cli_command_tree_fits_within_windows_1mib_stack`.
//!    We still reserve 8 MiB on Windows as defense-in-depth parity with
//!    macOS/Linux (docs/errors.md, 2026-12-01).
//! 3. Windows: the icon and the version properties embedded in `skillstar.exe`,
//!    which is what Explorer, the taskbar and the Installed apps list read for
//!    the installed app (D-133). A bare executable carries the generic exe tile.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg-bin=skillstar=-Wl,-no_compact_unwind");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        match env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg-bin=skillstar=/STACK:8388608"),
            Ok("gnu") => println!("cargo:rustc-link-arg-bin=skillstar=-Wl,--stack,8388608"),
            _ => {}
        }
        embed_windows_resources();
    }
}

/// What the resource script needs from cargo: where the package is, where the
/// script may write, and the product version.
struct ResourceContext {
    manifest_dir: PathBuf,
    out_dir: PathBuf,
    version: String,
}

impl ResourceContext {
    /// `None` when cargo left one of the three out; every build script gets
    /// all of them, so that is reported and nothing is embedded.
    fn from_env() -> Option<Self> {
        Some(Self {
            manifest_dir: PathBuf::from(env::var_os("CARGO_MANIFEST_DIR")?),
            out_dir: PathBuf::from(env::var_os("OUT_DIR")?),
            version: cargo_var("CARGO_PKG_VERSION")?,
        })
    }
}

/// Not set, or not UTF-8: the caller reports that the variable is missing.
fn cargo_var(name: &str) -> Option<String> {
    env::var(name).ok()
}

/// The product's icon and version properties, compiled into the `skillstar`
/// binary only.
///
/// A failure here is a `cargo:warning`, not a failed build: the window and the
/// tray icons come from the `.ico` the host writes at run time, so a machine
/// without a resource compiler still builds a working app. The release
/// workflow checks the shipped `.exe` for the resources before packaging it
/// (`scripts/release/windows-installer.ps1`).
fn embed_windows_resources() {
    let Some(context) = ResourceContext::from_env() else {
        println!(
            "cargo:warning=cargo did not say where to write skillstar.exe's resources; \
             the executable keeps the default icon"
        );
        return;
    };
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");
    println!(
        "cargo:rerun-if-changed={}",
        context.manifest_dir.join("gui/assets/icon.ico").display()
    );

    let script = context.out_dir.join("skillstar.rc");
    if let Err(error) = fs::write(&script, resource_script(&context)) {
        println!(
            "cargo:warning=could not write {}: {error}; skillstar.exe keeps the default icon",
            script.display()
        );
        return;
    }
    if let Err(error) =
        embed_resource::compile_for(&script, ["skillstar"], embed_resource::NONE)
            .manifest_optional()
    {
        println!(
            "cargo:warning=could not embed the icon and the version in skillstar.exe: {error}; \
             the window and the tray still show their icon, Explorer shows the default one"
        );
    }
}

/// `1.2.3` as the four 16-bit numbers of a fixed file version, `1,2,3,0`. What
/// follows `-` or `+` (a prerelease or build tag) is dropped, and a part that
/// is not a number counts as 0.
fn fixed_version(version: &str) -> String {
    let mut numbers = [0u16; 4];
    let release = version.split(['-', '+']).next().unwrap_or("");
    for (slot, part) in numbers.iter_mut().zip(release.split('.')) {
        if let Ok(parsed) = part.parse() {
            *slot = parsed;
        }
    }
    numbers
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// The resource script for `skillstar.exe`: the icon, and the version
/// properties (file description, product name, file version) of the file.
///
/// `FILEVERSION` and the like are the resource compiler's own keywords, so the
/// script includes nothing from the Windows SDK and LLVM-RC compiles it too.
fn resource_script(context: &ResourceContext) -> String {
    let fixed = fixed_version(&context.version);
    // A resource compiler reads `\\` as one backslash, and reads a lone one as
    // the start of an escape (`\U` of `\Users` to LLVM-RC).
    let icon = context
        .manifest_dir
        .join("gui/assets/icon.ico")
        .to_string_lossy()
        .replace('\\', "\\\\");
    let version = &context.version;
    let mut script = format!(
        "1 ICON \"{icon}\"\n\n1 VERSIONINFO\n\
         FILEVERSION {fixed}\nPRODUCTVERSION {fixed}\n\
         FILEFLAGSMASK 0x3f\nFILEOS 0x40004\nFILETYPE 0x1\nFILESUBTYPE 0x0\n"
    );
    // `\0` is left as written: the resource compiler turns it into the NUL a
    // version string ends with.
    script.push_str(&format!(
        r#"BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "SkillStar desktop shell and CLI\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "InternalName", "skillstar\0"
            VALUE "OriginalFilename", "skillstar.exe\0"
            VALUE "ProductName", "SkillStar\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    ));
    script
}
