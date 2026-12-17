use crate::repo_avatar::sanitize_github_owner;

/// `distinctSource`：source 去空后若等于技能名当没有。
pub fn distinct_source(source: Option<&str>, skill_name: &str) -> Option<String> {
    let trimmed = source?.trim();
    if trimmed.is_empty() || trimmed == skill_name.trim() {
        return None;
    }
    Some(trimmed.to_string())
}

/// `browserUrl`：http(s) 地址去掉尾斜杠与 .git 克隆后缀；不是地址 null。
pub fn browser_url(value: Option<&str>) -> Option<String> {
    let mut url = value.unwrap_or("").trim().to_string();
    let lower = url.to_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return None;
    }
    while url.ends_with('/') {
        url.pop();
    }
    if url.to_lowercase().ends_with(".git") {
        url.truncate(url.len() - 4);
    }
    while url.ends_with('/') {
        url.pop();
    }
    if url.is_empty() { None } else { Some(url) }
}

/// `githubPageUrl`：owner/repo[/path] → GitHub 页面地址；非法字符 null。
pub fn github_page_url(source: &str) -> Option<String> {
    let path = source.trim_matches('/');
    if path.is_empty() {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() < 2 {
        return None;
    }
    sanitize_github_owner(Some(parts[0]))?;
    let rest_ok = parts[1..].iter().all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    });
    if !rest_ok {
        return None;
    }
    Some(format!("https://github.com/{}", parts.join("/")))
}
