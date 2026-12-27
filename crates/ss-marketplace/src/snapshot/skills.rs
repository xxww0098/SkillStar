use super::*;

pub(crate) fn build_fts_query(query: &str) -> Option<String> {
    let tokens = tokenize_query(query);
    if tokens.is_empty() {
        None
    } else {
        Some(
            tokens
                .into_iter()
                .map(|token| format!("{token}*"))
                .collect::<Vec<_>>()
                .join(" OR "),
        )
    }
}

pub(crate) fn tokenize_query(query: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(query.len());
    for ch in query.chars() {
        if ch.is_alphanumeric() {
            cleaned.push(ch.to_ascii_lowercase());
        } else {
            cleaned.push(' ');
        }
    }

    cleaned
        .split_whitespace()
        .filter(|token| !token.is_empty())
        .map(|token| token.trim_matches('/').to_string())
        .filter(|token| !token.is_empty())
        .collect()
}

/// Rebuild the FTS row for a single skill after its `marketplace_skill` row was
/// upserted.
///
/// The FTS row's `rowid` mirrors the owning `marketplace_skill.rowid`, so both
/// the delete and the re-insert key on `rowid` (an O(log n) lookup) rather than
/// the tokenized `skill_key` column, which FTS5 cannot index for exact match and
/// would force a full FTS-index scan per call — see [`migrate_v8_to_v9`].
pub(crate) fn refresh_fts_entry_in_tx(tx: &Transaction<'_>, skill_key: &str) -> Result<()> {
    let mut select_stmt = tx
        .prepare_cached(
            "SELECT
                s.rowid,
                s.name,
                s.description,
                COALESCE(d.summary, ''),
                COALESCE(s.publisher_name, ''),
                COALESCE(s.repo_name, '')
             FROM marketplace_skill s
             LEFT JOIN marketplace_skill_detail d ON d.skill_key = s.skill_key
             WHERE s.skill_key = ?1",
        )
        .context("Failed to prepare marketplace skill FTS load")?;
    let row = select_stmt
        .query_row([skill_key], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .optional()
        .context("Failed to load marketplace skill for FTS refresh")?;

    let Some((rowid, name, description, summary, publisher_name, repo_name)) = row else {
        return Ok(());
    };

    tx.prepare_cached("DELETE FROM marketplace_skill_fts WHERE rowid = ?1")
        .context("Failed to prepare marketplace FTS delete")?
        .execute([rowid])
        .context("Failed to delete marketplace FTS entry")?;

    tx.prepare_cached(
        "INSERT INTO marketplace_skill_fts (
            rowid,
            skill_key,
            name,
            description,
            summary,
            publisher_name,
            repo_name
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .context("Failed to prepare marketplace FTS insert")?
    .execute(params![
        rowid,
        skill_key,
        name,
        description,
        summary,
        publisher_name,
        repo_name
    ])
    .context("Failed to insert marketplace FTS entry")?;

    Ok(())
}

pub(crate) fn upsert_skill_in_tx(
    tx: &Transaction<'_>,
    skill: &Skill,
    synced_at: &str,
) -> Result<Option<String>> {
    let source = skill
        .source
        .as_deref()
        .and_then(normalize_source)
        .or_else(|| {
            extract_github_source_from_url(&skill.git_url)
                .and_then(|value| normalize_source(&value))
        });
    let Some(source) = source else {
        return Ok(None);
    };

    let Some(name) = normalize_skill_name(&skill.name) else {
        return Ok(None);
    };
    let Some(skill_key) = build_skill_key(&source, &name) else {
        return Ok(None);
    };
    let (publisher_name, repo_name) = split_source(&source);
    let git_url = if skill.git_url.trim().is_empty() {
        format!("https://github.com/{source}")
    } else {
        skill.git_url.clone()
    };
    let author = skill.author.clone().unwrap_or_else(|| source.clone());
    let installs = skill.stars as i64;

    let changed = {
        let mut prev_stmt = tx
            .prepare_cached(
                "SELECT name, description, COALESCE(publisher_name, ''), COALESCE(repo_name, '')
                 FROM marketplace_skill WHERE skill_key = ?1",
            )
            .context("Failed to prepare existing skill FTS check")?;
        let prev = prev_stmt
            .query_row([&skill_key], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .optional()?;
        match prev {
            None => true,
            Some((p_name, p_desc, p_pub, p_repo)) => {
                let effective_desc = if skill.description.is_empty() {
                    p_desc.as_str()
                } else {
                    skill.description.as_str()
                };
                p_name != name
                    || p_desc != effective_desc
                    || p_pub != publisher_name
                    || p_repo != repo_name
            }
        }
    };

    tx.prepare_cached(
        "INSERT INTO marketplace_skill (
            skill_key,
            source,
            name,
            git_url,
            author,
            publisher_name,
            repo_name,
            description,
            installs,
            last_seen_remote_at,
            last_list_sync_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
        ON CONFLICT(skill_key) DO UPDATE SET
            source = excluded.source,
            name = excluded.name,
            git_url = excluded.git_url,
            author = excluded.author,
            publisher_name = excluded.publisher_name,
            repo_name = excluded.repo_name,
            description = CASE
                WHEN excluded.description <> '' THEN excluded.description
                ELSE marketplace_skill.description
            END,
            installs = MAX(marketplace_skill.installs, excluded.installs),
            last_seen_remote_at = excluded.last_seen_remote_at,
            last_list_sync_at = excluded.last_list_sync_at",
    )
    .context("Failed to prepare marketplace skill upsert")?
    .execute(params![
        skill_key,
        source,
        name,
        git_url.clone(),
        author,
        publisher_name,
        repo_name,
        skill.description,
        installs,
        synced_at
    ])
    .context("Failed to upsert marketplace skill snapshot row")?;

    if changed {
        refresh_fts_entry_in_tx(tx, &skill_key)?;
    }
    Ok(Some(skill_key))
}

pub(crate) fn upsert_skill_identity_in_tx(
    tx: &Transaction<'_>,
    source: &str,
    name: &str,
    installs: u32,
    synced_at: &str,
) -> Result<Option<String>> {
    let source = match normalize_source(source) {
        Some(value) => value,
        None => return Ok(None),
    };
    let name = match normalize_skill_name(name) {
        Some(value) => value,
        None => return Ok(None),
    };
    let (publisher_name, repo_name) = split_source(&source);
    let Some(skill_key) = build_skill_key(&source, &name) else {
        return Ok(None);
    };
    let git_url = format!("https://github.com/{source}");

    let changed = {
        let mut prev_stmt = tx
            .prepare_cached(
                "SELECT name, COALESCE(publisher_name, ''), COALESCE(repo_name, '')
                 FROM marketplace_skill WHERE skill_key = ?1",
            )
            .context("Failed to prepare existing skill identity FTS check")?;
        let prev = prev_stmt
            .query_row([&skill_key], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .optional()?;
        match prev {
            None => true,
            Some((p_name, p_pub, p_repo)) => {
                p_name != name
                    || p_pub != publisher_name
                    || p_repo != repo_name
            }
        }
    };

    tx.prepare_cached(
        "INSERT INTO marketplace_skill (
            skill_key,
            source,
            name,
            git_url,
            author,
            publisher_name,
            repo_name,
            description,
            installs,
            last_seen_remote_at,
            last_list_sync_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, '', ?8, ?9, ?9)
        ON CONFLICT(skill_key) DO UPDATE SET
            source = excluded.source,
            name = excluded.name,
            git_url = excluded.git_url,
            author = excluded.author,
            publisher_name = excluded.publisher_name,
            repo_name = excluded.repo_name,
            installs = MAX(marketplace_skill.installs, excluded.installs),
            last_seen_remote_at = excluded.last_seen_remote_at,
            last_list_sync_at = excluded.last_list_sync_at",
    )
    .context("Failed to prepare marketplace repo-skill identity upsert")?
    .execute(params![
        skill_key,
        source,
        name,
        git_url,
        source,
        publisher_name,
        repo_name,
        installs as i64,
        synced_at
    ])
    .context("Failed to upsert marketplace repo-skill identity row")?;

    if changed {
        refresh_fts_entry_in_tx(tx, &skill_key)?;
    }
    Ok(Some(skill_key))
}

pub(crate) fn upsert_detail_in_tx(
    tx: &Transaction<'_>,
    source: &str,
    name: &str,
    details: &MarketplaceSkillDetails,
    synced_at: &str,
) -> Result<()> {
    let Some(skill_key) = build_skill_key(source, name) else {
        return Ok(());
    };

    let audits_json = serde_json::to_string(&details.security_audits)
        .context("Failed to serialize marketplace security audits")?;
    tx.execute(
        "INSERT INTO marketplace_skill_detail (
            skill_key,
            summary,
            readme,
            weekly_installs,
            github_stars,
            first_seen,
            security_audits_json,
            last_detail_sync_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT(skill_key) DO UPDATE SET
            summary = excluded.summary,
            readme = excluded.readme,
            weekly_installs = excluded.weekly_installs,
            github_stars = excluded.github_stars,
            first_seen = excluded.first_seen,
            security_audits_json = excluded.security_audits_json,
            last_detail_sync_at = excluded.last_detail_sync_at",
        params![
            skill_key,
            details.summary,
            details.readme,
            details.weekly_installs,
            details.github_stars.map(|value| value as i64),
            details.first_seen,
            audits_json,
            synced_at
        ],
    )
    .context("Failed to upsert marketplace detail snapshot row")?;
    refresh_fts_entry_in_tx(tx, &skill_key)?;
    Ok(())
}

pub(crate) fn delete_listing_scope_in_tx(tx: &Transaction<'_>, scope: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM marketplace_listing WHERE listing_type = ?1",
        [scope],
    )
    .with_context(|| format!("Failed to clear marketplace listing scope: {scope}"))?;
    Ok(())
}

pub(crate) fn cleanup_stale_skills_in_tx(tx: &Transaction<'_>) -> Result<()> {
    let cutoff = (Utc::now() - Duration::days(STALE_SKILL_RETENTION_DAYS)).to_rfc3339();

    let candidates: Vec<(i64, String, String)> = {
        let mut stmt = tx
            .prepare_cached(
                "SELECT rowid, skill_key, name
                 FROM marketplace_skill
                 WHERE last_seen_remote_at IS NOT NULL
                   AND last_seen_remote_at < ?1",
            )
            .context("Failed to prepare stale marketplace skill query")?;
        let rows = stmt
            .query_map([cutoff], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .context("Failed to scan stale marketplace skills")?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .context("Failed to decode stale marketplace skill row")?
    };

    if candidates.is_empty() {
        return Ok(());
    }

    let installed_markers = installed_markers();
    for (rowid, skill_key, name) in candidates {
        if installed_markers.contains(&skill_key)
            || installed_markers.contains(&name.to_ascii_lowercase())
        {
            continue;
        }

        tx.prepare_cached("DELETE FROM marketplace_listing WHERE skill_key = ?1")?
            .execute([skill_key.as_str()])
            .context("Failed to delete stale marketplace listing rows")?;
        tx.prepare_cached("DELETE FROM marketplace_repo_skill WHERE skill_key = ?1")?
            .execute([skill_key.as_str()])
            .context("Failed to delete stale marketplace repo-skill rows")?;
        tx.prepare_cached("DELETE FROM marketplace_skill_detail WHERE skill_key = ?1")?
            .execute([skill_key.as_str()])
            .context("Failed to delete stale marketplace detail row")?;
        tx.prepare_cached("DELETE FROM marketplace_skill_fts WHERE rowid = ?1")?
            .execute([rowid])
            .context("Failed to delete stale marketplace FTS row")?;
        tx.prepare_cached("DELETE FROM marketplace_skill WHERE skill_key = ?1")?
            .execute([skill_key.as_str()])
            .context("Failed to delete stale marketplace skill row")?;
    }

    Ok(())
}
