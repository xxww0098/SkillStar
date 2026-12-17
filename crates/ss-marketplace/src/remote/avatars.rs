pub fn sanitize_github_owner(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let clean = raw.trim().trim_start_matches('@');
    let bytes = clean.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= 39
        && (bytes[0].is_ascii_alphanumeric() || bytes[0] == b'_')
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-');
    valid.then(|| clean.to_string())
}

use anyhow::{Result, ensure};
use ss_core::infra::{
    fs_ops::atomic_write, http_client::probe_http_client, paths::avatars_cache_dir,
};
use std::time::Duration;

const MAX_BYTES: usize = 2 * 1024 * 1024;
static FETCHES: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

fn is_avatar(bytes: &[u8]) -> bool {
    (32..=MAX_BYTES).contains(&bytes.len())
        && (bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.starts_with(&[0xff, 0xd8])
            || bytes.starts_with(b"GIF87a")
            || bytes.starts_with(b"GIF89a")
            || (bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"))
}

/// Return the cached bytes or fetch the public avatar through the application proxy.
pub async fn github_avatar(owner: &str) -> Result<Vec<u8>> {
    let owner = sanitize_github_owner(Some(owner))
        .ok_or_else(|| anyhow::anyhow!("invalid GitHub owner"))?;
    let path = avatars_cache_dir().join(format!("{owner}.png"));
    let _permit = FETCHES.acquire().await?;
    if let Ok(meta) = tokio::fs::metadata(&path).await
        && meta.len() <= MAX_BYTES as u64
        && let Ok(bytes) = tokio::fs::read(&path).await
        && is_avatar(&bytes)
    {
        return Ok(bytes);
    }
    let client = probe_http_client(Duration::from_secs(10))?;
    let mut response = client
        .get(format!("https://github.com/{owner}.png?size=120"))
        .send()
        .await?
        .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(bytes.len() + chunk.len() <= MAX_BYTES, "avatar too large");
        bytes.extend_from_slice(&chunk);
    }
    ensure!(is_avatar(&bytes), "unsupported avatar format");
    tokio::task::spawn_blocking(move || {
        if let Err(error) = atomic_write(&path, &bytes) {
            tracing::debug!(%error, "avatar cache unavailable");
        }
        bytes
    })
    .await
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_short_oversized_and_non_image_responses() {
        let mut png = vec![0; 32];
        png[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        assert!(is_avatar(&png));
        assert!(!is_avatar(&png[..8]));
        assert!(!is_avatar(&[b'<'; 80]));
        png.resize(MAX_BYTES + 1, 0);
        assert!(!is_avatar(&png));
    }
}
