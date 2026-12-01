//! Link flags for the product binary only.
//!
//! 1. macOS: the debug link of `skillstar` prints `ld: __eh_frame section too
//!    large (max 16MB)` because its own unwind tables outgrow ld64's compact
//!    unwind encoding. The cure is `-Wl,-no_compact_unwind`, scoped to the
//!    product binary so test binaries keep working stack unwinding (docs/errors.md,
//!    2026-10-09 and 2026-11-15).
//! 2. Windows: Clap derive's debug `augment_subcommands` frames (`Commands` +
//!    `ChannelCommand` ≈ 1,010 KiB) exceed Windows' default 1 MiB main-thread
//!    stack and overflow on startup (`ss-bin --test cli_startup`). Reserve 8 MiB
//!    for `skillstar` to match macOS/Linux (docs/errors.md, 2026-12-01).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg-bin=skillstar=-Wl,-no_compact_unwind");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => println!("cargo:rustc-link-arg-bin=skillstar=/STACK:8388608"),
            Ok("gnu") => println!("cargo:rustc-link-arg-bin=skillstar=-Wl,--stack,8388608"),
            _ => {}
        }
    }
}
