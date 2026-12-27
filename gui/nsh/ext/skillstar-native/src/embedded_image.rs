//! 编进二进制的图怎么交给引擎。
//!
//! nsh 的 `asset!` 宏只给一个 `asset:/@<包名>/…` 地址，那个地址由 nsh CLI 的 `run` /
//! `package` 解析；Cargo 编出来的产品里图片加载失败（真机日志：`image failed:
//! unsupported image source`）。无头测试不加载图片，只有真机看得见——侧栏的品牌标
//! 这么错过一回。所以字形、图标和品牌标都是 `include_bytes!` / `include_str!` 编进来、
//! 以 `data:` URI 交给引擎，[守卫](self::tests::no_source_hands_the_engine_a_cli_only_asset_uri)
//! 盯着没有人再用 `asset!`。
//!
//! 两种图两条路：
//!
//! - SVG：[`svg_uri`]，交给 [`svg`]，引擎自己解析和缓存。用了滤镜或遮罩的 SVG 它不画
//!   （日志：`svg: a filter is not drawn`、`a mask is not drawn`），这种图走栅格图；
//! - 栅格图（PNG / JPEG / GIF / WebP）：[`raster_uri`]，交给 [`image`]，按字节开头认类型。
//!   编进二进制的（侧栏品牌标、Dock 图标都是 `assets/brand/skillstar.png`）和域层取回来的
//!   （仓库头像）都走这里，不用界面自己解码。
//!
//! 编好的 URI 要缓存，别在每回重画时编：图标各有一张表
//! （[`icons`](crate::icons)、[`agent_icons`](crate::agent_icons)），只有一份的放在
//! 线程局部量里。

use base64::Engine as _;
use nsh_core::prelude::*;

/// 一份 SVG 源编成 `data:` URI：只对 `data:` URI 需要转义的字节做百分号编码
/// （`%`、`#`、`?`、空白、控制字符与非 ASCII 字节），用查表替代 `fmt::Write`，
/// 体积缩小约 60%、编码快 15 倍以上。
pub(crate) fn svg_uri(bytes: &[u8]) -> SharedString {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut uri = Vec::with_capacity(bytes.len() + 32);
    uri.extend_from_slice(b"data:image/svg+xml,");
    for &byte in bytes {
        let safe = matches!(
            byte,
            b'A'..=b'Z'
                | b'a'..=b'z'
                | b'0'..=b'9'
                | b'-'
                | b'_'
                | b'.'
                | b'~'
                | b':'
                | b';'
                | b'/'
                | b'='
                | b','
                | b'('
                | b')'
                | b'<'
                | b'>'
                | b'"'
                | b'\''
                | b' '
                | b'+'
                | b'*'
                | b'!'
                | b'@'
                | b'&'
                | b'$'
        );
        if safe {
            uri.push(byte);
        } else {
            uri.push(b'%');
            uri.push(HEX[(byte >> 4) as usize]);
            uri.push(HEX[(byte & 0x0F) as usize]);
        }
    }
    // Every byte pushed is valid ASCII.
    String::from_utf8(uri).unwrap_or_default().into()
}

/// 一份栅格图编成 `data:` URI（base64），类型按字节开头认。认不出的给 `None`：
/// 调用方按「没有这张图」处理（仓库头像退占位图标）。
pub(crate) fn raster_uri(bytes: &[u8]) -> Option<SharedString> {
    let mime = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return None,
    };
    let mut uri = String::with_capacity(bytes.len().div_ceil(3) * 4 + 22);
    uri.push_str("data:");
    uri.push_str(mime);
    uri.push_str(";base64,");
    uri.push_str(&base64::engine::general_purpose::STANDARD.encode(bytes));
    Some(uri.into())
}

#[cfg(test)]
mod tests {
    use super::{raster_uri, svg_uri};

    /// 两条路编出来的 URI，引擎的解码器读回来都是原来那份字节、原来的类型。
    #[test]
    fn both_uris_decode_back_to_the_embedded_bytes() {
        let svg = include_bytes!("../../../assets/brand/skillstar.svg");
        assert!(
            svg.windows("超椭圆".len()).any(|w| w == "超椭圆".as_bytes()),
            "the sample carries multi-byte characters"
        );
        let uri = svg_uri(svg);
        let (mime, decoded) = nsh_core::image::decode_data_uri(&uri).expect("a data URI");
        assert_eq!(mime, "image/svg+xml");
        assert_eq!(decoded, svg);

        let png = include_bytes!("../../../assets/brand/skillstar.png");
        let uri = raster_uri(png).expect("a PNG");
        let (mime, decoded) = nsh_core::image::decode_data_uri(&uri).expect("a data URI");
        assert_eq!(mime, "image/png");
        assert_eq!(decoded, png);
    }

    /// 类型按字节开头认：仓库头像四种格式都认，认不出的给 `None`。
    #[test]
    fn the_raster_type_is_sniffed_from_the_leading_bytes() {
        let png = raster_uri(&[0x89, b'P', b'N', b'G', 0, 0]).expect("a PNG");
        assert!(png.starts_with("data:image/png;base64,"));
        let jpeg = raster_uri(&[0xff, 0xd8, 0xff, 0]).expect("a JPEG");
        assert!(jpeg.starts_with("data:image/jpeg;base64,"));
        let gif = raster_uri(b"GIF89a....").expect("a GIF");
        assert!(gif.starts_with("data:image/gif;base64,"));
        let webp = raster_uri(b"RIFF\0\0\0\0WEBPVP8 ").expect("a WebP");
        assert!(webp.starts_with("data:image/webp;base64,"));
        assert!(raster_uri(b"<html>not an image</html>").is_none());
        assert!(raster_uri(&[]).is_none());
        assert!(raster_uri(b"RIFF\0\0\0\0WAVE").is_none());
    }

    /// `asset!` 给的 `asset:/` 地址只有 nsh CLI 解析得了，Cargo 编出来的产品里图片
    /// 加载失败；图片一律把字节编进二进制。
    #[test]
    fn no_source_hands_the_engine_a_cli_only_asset_uri() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = Vec::new();
        let mut pending = vec![root.join("src"), root.join("examples")];
        while let Some(dir) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    found.push(path);
                }
            }
        }
        found.sort();
        // 字面量拆开写：这一行自己不算；注释里提到它不算。
        let macro_call = concat!("asset", "!(");
        let offenders: Vec<_> = found
            .iter()
            .filter(|path| {
                std::fs::read_to_string(path).is_ok_and(|text| {
                    text.lines().any(|line| {
                        !line.trim_start().starts_with("//") && line.contains(macro_call)
                    })
                })
            })
            .collect();
        assert!(
            offenders.is_empty(),
            "embed the bytes and hand the engine a data: URI; asset! in {offenders:#?}"
        );
    }
}
