use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

use serde_json::Value;

use crate::store_lock;

pub(super) fn share(home: &Path) -> Result<(), String> {
    let mut errors = Vec::new();
    for name in ["sessions", "archived_sessions"] {
        share_tree(&home.join(name), &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "更新 Codex 会话可见范围失败: {}",
            errors.join(", ")
        ))
    }
}

fn share_tree(root: &Path, errors: &mut Vec<String>) {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            errors.push(format!("{}: {error}", root.display()));
            return;
        }
    };
    for entry in entries {
        let result = entry.and_then(|entry| Ok((entry.path(), entry.file_type()?)));
        let (path, kind) = match result {
            Ok(entry) => entry,
            Err(error) => {
                errors.push(format!("{}: {error}", root.display()));
                continue;
            }
        };
        if kind.is_dir() {
            share_tree(&path, errors);
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let compressed = name.ends_with(".jsonl.zst");
        if kind.is_file()
            && name.starts_with("rollout-")
            && (compressed || name.ends_with(".jsonl"))
        {
            if let Err(error) = share_rollout(&path, compressed) {
                errors.push(format!("{}: {error}", path.display()));
            }
        }
    }
}

fn share_rollout(path: &Path, compressed: bool) -> Result<(), String> {
    let input = File::open(path).map_err(|error| error.to_string())?;
    if compressed {
        let reader = zstd::stream::read::Decoder::new(input).map_err(|error| error.to_string())?;
        rewrite_header(path, BufReader::new(reader), true)
    } else {
        rewrite_header(path, BufReader::new(input), false)
    }
}

fn rewrite_header(path: &Path, mut reader: impl BufRead, compressed: bool) -> Result<(), String> {
    let mut header = String::new();
    reader
        .read_line(&mut header)
        .map_err(|error| error.to_string())?;
    if header.trim().is_empty() {
        return Ok(());
    }
    let mut record: Value = serde_json::from_str(&header).map_err(|error| error.to_string())?;
    if record.get("type").and_then(Value::as_str) != Some("session_meta")
        || record
            .pointer("/payload/account_scoped")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Ok(());
    }
    record["payload"]["account_scoped"] = Value::Bool(false);
    let newline = &header[header.trim_end_matches(['\r', '\n']).len()..];
    let mut updated = serde_json::to_string(&record).map_err(|error| error.to_string())?;
    updated.push_str(newline);

    store_lock::atomic_write_with(path, |output| {
        if compressed {
            let mut encoder = zstd::stream::write::Encoder::new(output, 3)?;
            encoder.write_all(updated.as_bytes())?;
            io::copy(&mut reader, &mut encoder)?;
            encoder.finish()?;
        } else {
            output.write_all(updated.as_bytes())?;
            io::copy(&mut reader, output)?;
        }
        Ok(())
    })
}
