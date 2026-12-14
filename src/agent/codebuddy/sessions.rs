use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::SessionInfo;

pub(in crate::agent) fn base() -> PathBuf {
    if let Some(dir) = std::env::var_os("CODEBUDDY_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    super::super::home().join(".codebuddy")
}

/// CodeBuddy Code keys `projects/<name>` with `compressWorkspacePathName`:
/// only `/`, `\` and `:` become `-`, leading/trailing dashes are dropped and
/// runs of dashes are collapsed. Names longer than 255 UTF-8 bytes are
/// truncated at a code-point boundary (180 bytes) and suffixed with a djb2
/// base-36 hash. Claude's "every non-alphanumeric" encoding does not match.
pub(crate) fn project_dir(base: &Path, cwd: &Path) -> PathBuf {
    base.join("projects")
        .join(compress_workspace_path_name(&cwd.to_string_lossy()))
}

fn normalize_workspace_path_base(path: &str) -> String {
    let replaced: String = path
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' => '-',
            _ => character,
        })
        .collect();
    let mut normalized = String::new();
    let mut last_was_dash = false;
    for character in replaced.trim_matches('-').chars() {
        if character == '-' {
            if !last_was_dash {
                normalized.push(character);
            }
            last_was_dash = true;
        } else {
            normalized.push(character);
            last_was_dash = false;
        }
    }
    normalized
}

fn compress_workspace_path_name(path: &str) -> String {
    let normalized = normalize_workspace_path_base(path);
    if normalized.len() <= 255 {
        return normalized;
    }
    let mut truncated = String::new();
    let mut bytes = 0;
    for character in normalized.chars() {
        let width = character.len_utf8();
        if bytes + width > 180 {
            break;
        }
        truncated.push(character);
        bytes += width;
    }
    format!("{truncated}-{}", djb2_base36(normalized.as_bytes()))
}

fn djb2_base36(bytes: &[u8]) -> String {
    let mut hash: u32 = 5381;
    for byte in bytes {
        hash = hash.wrapping_mul(33) ^ u32::from(*byte);
    }
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut value = u64::from(hash);
    let mut encoded = Vec::new();
    loop {
        encoded.push(DIGITS[(value % 36) as usize]);
        value /= 36;
        if value == 0 {
            break;
        }
    }
    encoded.reverse();
    String::from_utf8(encoded).unwrap_or_default()
}

fn newest_jsonl(dir: &Path) -> Option<(SystemTime, PathBuf, String)> {
    let mut best: Option<(SystemTime, PathBuf, String)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("jsonl") {
            continue;
        }
        let Some(stem) = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) else {
            continue;
        };
        if best
            .as_ref()
            .map(|(current, _, _)| modified > *current)
            .unwrap_or(true)
        {
            best = Some((modified, path, stem));
        }
    }
    best
}

pub(in crate::agent) fn list(base: &Path, cwd: &Path) -> Vec<String> {
    let dir = project_dir(base, cwd);
    let mut found: Vec<(SystemTime, String)> = Vec::new();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("jsonl") {
            continue;
        }
        let (Some(stem), Ok(modified)) = (
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_string),
            entry.metadata().and_then(|metadata| metadata.modified()),
        ) else {
            continue;
        };
        found.push((modified, stem));
    }
    found.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    found.into_iter().map(|(_, id)| id).collect()
}

pub(in crate::agent) fn latest(base: &Path, cwd: &Path) -> Option<String> {
    newest_jsonl(&project_dir(base, cwd)).map(|(_, _, id)| id)
}

// CBC writes cwd with JSON-escaped backslashes; a raw substring read would
// keep the doubled backslashes, so decode the JSON string before comparing paths.
fn transcript_cwd(path: &Path) -> Option<PathBuf> {
    use std::io::BufRead;

    let file = std::fs::File::open(path).ok()?;
    for line in std::io::BufReader::new(file)
        .lines()
        .take(30)
        .map_while(Result::ok)
    {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        if let Some(cwd) = value.get("cwd").and_then(serde_json::Value::as_str) {
            return Some(PathBuf::from(cwd));
        }
    }
    None
}

pub(in crate::agent) fn recent(base: &Path, limit: usize) -> Vec<SessionInfo> {
    let Ok(entries) = std::fs::read_dir(base.join("projects")) else {
        return Vec::new();
    };
    let mut directories: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            metadata
                .is_dir()
                .then(|| Some((metadata.modified().ok()?, entry.path())))?
        })
        .collect();
    directories.sort_by_key(|directory| std::cmp::Reverse(directory.0));
    directories.truncate(limit);
    directories
        .into_iter()
        .filter_map(|(_, directory)| {
            let (updated, path, id) = newest_jsonl(&directory)?;
            Some(SessionInfo {
                agent: "codebuddy".to_string(),
                session_id: id,
                cwd: transcript_cwd(&path)?,
                updated,
            })
        })
        .collect()
}
