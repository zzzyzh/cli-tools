use std::fs;
use std::io;
use std::io::IsTerminal;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use clap::Subcommand;
use serde::Deserialize;
use serde::Serialize;

use crate::store_lock;
use crate::utils;

const KEYCHAIN_SERVICE: &str = "gemini";
const KEYRING_PREFIX: &str = "go-keyring-base64:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LoginKind {
    Legacy,
    Unified,
}

impl LoginKind {
    fn account(self) -> &'static str {
        match self {
            Self::Legacy => "antigravity",
            Self::Unified => "antigravity-unified",
        }
    }

    // 两个条目可以同时存在。agy 通过空的会话标记选择统一登录。
    fn active(marker: &Path, enabled: bool) -> Result<Self, String> {
        if enabled
            && marker
                .try_exists()
                .map_err(|e| format!("读取 agy 会话标记失败: {e}"))?
        {
            Ok(Self::Unified)
        } else {
            Ok(Self::Legacy)
        }
    }

    fn activate(self, marker: &Path) -> Result<(), String> {
        match self {
            Self::Unified => {
                if let Some(parent) = marker.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("创建 agy 目录失败: {e}"))?;
                }
                match utils::private_create_new_options().open(marker) {
                    Ok(_) => Ok(()),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
                    Err(e) => Err(format!("创建 agy 会话标记失败: {e}")),
                }
            }
            Self::Legacy => match fs::remove_file(marker) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(format!("移除 agy 会话标记失败: {e}")),
            },
        }
    }
}

fn unified_enabled(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "" | "1" | "true" | "on"
    )
}

#[derive(Debug, Subcommand)]
pub(super) enum AgyCommand {
    /// List stored agy accounts.
    List,
    /// Save the current agy login, or a credential file holding the JSON agy keeps in the keychain.
    Import {
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
        #[arg(long)]
        label: Option<String>,
    },
    /// Sign in to another account in agy, then save it. The current login is saved first.
    Login {
        #[arg(long)]
        label: Option<String>,
    },
    /// Switch the agy login to a stored account.
    Switch { account: String },
    /// Delete a stored agy account by list index, id, label, or email.
    Delete {
        account: String,
        /// Skip the interactive confirmation prompt.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgyStore {
    accounts: Vec<AgyAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgyAccount {
    id: String,
    label: String,
    email: String,
    credential: String,
    added_at: i64,
    updated_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AgyAccountSummary<'a> {
    id: &'a str,
    label: &'a str,
    email: &'a str,
    is_current: bool,
    added_at: i64,
    updated_at: i64,
}

impl AgyAccount {
    fn summary(&self, current_email: Option<&str>) -> AgyAccountSummary<'_> {
        AgyAccountSummary {
            id: &self.id,
            label: &self.label,
            email: &self.email,
            is_current: current_email.is_some_and(|email| self.email.eq_ignore_ascii_case(email)),
            added_at: self.added_at,
            updated_at: self.updated_at,
        }
    }
}

pub(super) fn run(command: AgyCommand, store_path: &Path, json: bool) -> Result<(), String> {
    let path = store_path.with_file_name("agy-accounts.json");
    let mut store = read_store(&path)?;
    let marker = dirs::home_dir()
        .ok_or("无法定位 agy 用户目录")?
        .join(".gemini/antigravity-unified-session");
    let enabled = unified_enabled(&std::env::var("AGY_UNIFIED_LOGIN").unwrap_or_default());
    let active = LoginKind::active(&marker, enabled)?;
    match command {
        AgyCommand::List => {
            let current = read_live(active)?
                .map(|credential| credential_email(&credential))
                .transpose()?;
            print_accounts(&store, current.as_deref(), json)
        }
        AgyCommand::Import { path: file, label } => {
            let from_live = file.is_none();
            let credential = match file {
                Some(file) => read_credential_file(&file)?,
                None => read_live(active)?.ok_or("agy 当前未登录")?,
            };
            let index = upsert(&mut store, credential, label)?;
            write_store(&path, &store)?;
            print_result("saved", &store.accounts[index], from_live, json)
        }
        AgyCommand::Login { label } => {
            let previous = read_live(active)?;
            if let Some(credential) = previous.clone() {
                let index = upsert(&mut store, credential, None)?;
                write_store(&path, &store)?;
                eprintln!("已保存当前 agy 登录 {}", store.accounts[index].email);
            }
            delete_live(active)?;
            eprintln!("请在 agy 中完成登录，然后退出 agy。");
            let launched = Command::new("agy").status();
            let current = LoginKind::active(&marker, enabled)?;
            let Some(credential) = read_live(current)? else {
                if let Some(previous) = &previous {
                    write_live(active, previous)?;
                }
                if enabled {
                    active.activate(&marker)?;
                }
                return Err(match (launched, previous.is_some()) {
                    (Err(error), _) => format!("启动 agy 失败: {error}"),
                    (Ok(_), true) => "未检测到新的 agy 登录，已恢复原登录".to_string(),
                    (Ok(_), false) => "未检测到新的 agy 登录".to_string(),
                });
            };
            let index = upsert(&mut store, credential, label)?;
            write_store(&path, &store)?;
            print_result("saved", &store.accounts[index], true, json)
        }
        AgyCommand::Switch { account } => {
            let index = resolve(&store, &account)?;
            let current = read_live(active)?;
            if let Some(credential) = &current {
                upsert(&mut store, credential.clone(), None)?;
            }
            let target = credential_kind(&store.accounts[index].credential)?;
            if target == LoginKind::Unified && !enabled {
                return Err("统一登录已关闭，请先执行 unset AGY_UNIFIED_LOGIN".to_string());
            }
            let existing = if active == target {
                current
            } else {
                let other = read_live(target)?;
                if let Some(credential) = &other {
                    save_untracked(&mut store, credential)?;
                }
                other
            };
            write_store(&path, &store)?;
            let credential = &store.accounts[index].credential;
            if existing.as_ref() != Some(credential) {
                write_live(target, credential)?;
            }
            if active != target {
                target.activate(&marker)?;
            }
            if LoginKind::active(&marker, enabled)? != target {
                return Err("agy 会话标记与目标登录不一致".into());
            }
            print_result("switched to", &store.accounts[index], true, json)
        }
        AgyCommand::Delete { account, yes } => {
            let index = resolve(&store, &account)?;
            if !yes {
                super::confirm_account_deletion(
                    &store.accounts[index].label,
                    &store.accounts[index].id,
                    io::stdin().is_terminal(),
                )?;
            }
            let account = store.accounts.remove(index);
            write_store(&path, &store)?;
            print_result("deleted", &account, false, json)
        }
    }
}

fn read_store(path: &Path) -> Result<AgyStore, String> {
    match store_lock::read_optional(path)? {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("读取 agy 账号库失败 {}: {error}", path.display())),
        None => Ok(AgyStore::default()),
    }
}

fn write_store(path: &Path, store: &AgyStore) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(store).map_err(|error| error.to_string())?;
    store_lock::atomic_write(path, &bytes)
}

// 文件里可以是钥匙串原值，也可以是解码后的 JSON；统一存成 agy 写钥匙串时的编码。
fn read_credential_file(path: &Path) -> Result<String, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("读取 agy 凭据文件失败 {}: {error}", path.display()))?;
    let content = content.trim();
    if content.starts_with(KEYRING_PREFIX) {
        Ok(content.to_string())
    } else {
        Ok(format!("{KEYRING_PREFIX}{}", STANDARD.encode(content)))
    }
}

fn decode_credential(credential: &str) -> Result<serde_json::Value, String> {
    let bytes = match credential.strip_prefix(KEYRING_PREFIX) {
        Some(encoded) => STANDARD
            .decode(encoded)
            .map_err(|_| "agy 登录凭据格式无法识别".to_string())?,
        None => credential.as_bytes().to_vec(),
    };
    serde_json::from_slice(&bytes).map_err(|_| "agy 登录凭据格式无法识别".to_string())
}

fn credential_kind(credential: &str) -> Result<LoginKind, String> {
    if decode_credential(credential)?["unified"] == true {
        Ok(LoginKind::Unified)
    } else {
        Ok(LoginKind::Legacy)
    }
}

fn credential_email(credential: &str) -> Result<String, String> {
    decode_credential(credential)?
        .get("id_token_email")
        .and_then(serde_json::Value::as_str)
        .filter(|email| !email.is_empty())
        .map(str::to_string)
        .ok_or_else(|| "agy 登录凭据缺少邮箱".to_string())
}

// 切换登录类型前保留另一条目中尚未导入的账号，避免旧凭据覆盖账号库中的新登录。
fn save_untracked(store: &mut AgyStore, credential: &str) -> Result<(), String> {
    let email = credential_email(credential)?;
    if !store
        .accounts
        .iter()
        .any(|a| a.email.eq_ignore_ascii_case(&email))
    {
        upsert(store, credential.to_owned(), None)?;
    }
    Ok(())
}

fn upsert(
    store: &mut AgyStore,
    credential: String,
    label: Option<String>,
) -> Result<usize, String> {
    let email = credential_email(&credential)?;
    let label = label
        .map(|label| label.trim().to_string())
        .filter(|label| !label.is_empty());
    let now = utils::now_unix_seconds();
    if let Some(index) = store
        .accounts
        .iter()
        .position(|account| account.email.eq_ignore_ascii_case(&email))
    {
        let account = &mut store.accounts[index];
        if account.credential != credential {
            account.credential = credential;
            account.updated_at = now;
        }
        if let Some(label) = label {
            account.label = label;
        }
        return Ok(index);
    }
    store.accounts.push(AgyAccount {
        id: uuid::Uuid::new_v4().to_string(),
        label: label.unwrap_or_else(|| email.clone()),
        email,
        credential,
        added_at: now,
        updated_at: now,
    });
    Ok(store.accounts.len() - 1)
}

fn resolve(store: &AgyStore, raw_ref: &str) -> Result<usize, String> {
    let raw_ref = raw_ref.trim();
    if let Ok(position) = raw_ref.parse::<usize>() {
        if (1..=store.accounts.len()).contains(&position) {
            return Ok(position - 1);
        }
    }
    let matching = |matches: &dyn Fn(&AgyAccount) -> bool| {
        store
            .accounts
            .iter()
            .enumerate()
            .filter(|(_, account)| matches(account))
            .map(|(index, _)| index)
            .collect::<Vec<_>>()
    };
    let mut candidates = matching(&|account| {
        account.id == raw_ref
            || account.label.eq_ignore_ascii_case(raw_ref)
            || account.email.eq_ignore_ascii_case(raw_ref)
    });
    if candidates.is_empty() {
        let query = raw_ref.to_ascii_lowercase();
        candidates = matching(&|account| {
            account.id.starts_with(&query)
                || account.label.to_ascii_lowercase().contains(&query)
                || account.email.to_ascii_lowercase().contains(&query)
        });
    }
    match candidates.as_slice() {
        [index] => Ok(*index),
        [] => Err(format!("找不到 agy 账号: {raw_ref}")),
        _ => Err(format!(
            "agy 账号匹配不唯一: {}",
            candidates
                .iter()
                .map(|index| format!("{}:{}", index + 1, store.accounts[*index].label))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn print_accounts(store: &AgyStore, current_email: Option<&str>, json: bool) -> Result<(), String> {
    let summaries = store
        .accounts
        .iter()
        .map(|account| account.summary(current_email))
        .collect::<Vec<_>>();
    if json {
        return super::print_json(&summaries);
    }
    println!(
        "{:<4} {:<1} {:<8} {:<28} {}",
        "#", "*", "id", "label", "email"
    );
    for (index, account) in summaries.iter().enumerate() {
        println!(
            "{:<4} {:<1} {:<8} {:<28} {}",
            index + 1,
            if account.is_current { "*" } else { "" },
            utils::short_account(account.id),
            super::truncate_cell(account.label, 28),
            account.email
        );
    }
    Ok(())
}

fn print_result(
    action: &str,
    account: &AgyAccount,
    is_current: bool,
    json: bool,
) -> Result<(), String> {
    let current_email = is_current.then_some(account.email.as_str());
    if json {
        return super::print_json(
            &serde_json::json!({ "account": account.summary(current_email) }),
        );
    }
    println!("{action} {} ({})", account.label, account.email);
    Ok(())
}

fn read_live(kind: LoginKind) -> Result<Option<String>, String> {
    let output = security(
        &[
            "find-generic-password",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            kind.account(),
            "-w",
        ],
        None,
    )?;
    match output.status.code() {
        Some(0) => {
            let mut credential = String::from_utf8(output.stdout)
                .map_err(|_| "agy 登录凭据格式无法识别".to_string())?;
            if credential.ends_with('\n') {
                credential.pop();
            }
            Ok(Some(credential))
        }
        Some(44) => Ok(None),
        _ => Err(security_error("读取", &output)),
    }
}

fn write_live(kind: LoginKind, credential: &str) -> Result<(), String> {
    // 经 stdin 交给 `security -i`，凭据不出现在进程参数里；条目访问权限与 agy 自己写入时一致。
    let account = kind.account();
    let hex = credential
        .bytes()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let output = security(
        &["-i"],
        Some(format!(
            "add-generic-password -U -s {KEYCHAIN_SERVICE} -a {account} -X {hex}\n"
        )),
    )?;
    if !output.status.success() || read_live(kind)?.as_deref() != Some(credential) {
        return Err("写入 agy 钥匙串后校验失败".into());
    }
    Ok(())
}

fn delete_live(kind: LoginKind) -> Result<(), String> {
    let output = security(
        &[
            "delete-generic-password",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            kind.account(),
        ],
        None,
    )?;
    match output.status.code() {
        Some(0 | 44) => Ok(()),
        _ => Err(security_error("删除", &output)),
    }
}

fn security_error(action: &str, output: &Output) -> String {
    format!(
        "{action} agy 钥匙串失败: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )
}

#[cfg(target_os = "macos")]
fn security(args: &[&str], input: Option<String>) -> Result<Output, String> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new("/usr/bin/security")
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("启动 security 失败: {error}"))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin
            .write_all(input.as_bytes())
            .map_err(|error| format!("写入 security 输入失败: {error}"))?;
    }
    child
        .wait_with_output()
        .map_err(|error| format!("等待 security 失败: {error}"))
}

#[cfg(not(target_os = "macos"))]
fn security(_args: &[&str], _input: Option<String>) -> Result<Output, String> {
    Err("agy 账号切换目前仅支持 macOS".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credential(email: &str, token: &str) -> String {
        let value = serde_json::json!({
            "token": {"access_token": token, "refresh_token": "synthetic-refresh"},
            "auth_method": "consumer",
            "id_token_email": email,
        });
        format!("{KEYRING_PREFIX}{}", STANDARD.encode(value.to_string()))
    }

    #[test]
    fn chooses_keychain_item_from_original_credential() {
        let old = credential("legacy@example.com", "t");
        assert_eq!(credential_kind(&old).unwrap().account(), "antigravity");
        let plain = r#"{"id_token_email":"new@example.com","unified":true}"#;
        let encoded = format!("{KEYRING_PREFIX}{}", STANDARD.encode(plain));
        for raw in [plain, encoded.as_str()] {
            assert_eq!(
                credential_kind(raw).unwrap().account(),
                "antigravity-unified"
            );
            assert_eq!(credential_email(raw).unwrap(), "new@example.com");
        }
        assert_eq!(
            credential_kind(r#"{"unified":false}"#).unwrap(),
            LoginKind::Legacy
        );
    }

    #[test]
    fn session_marker_round_trips_and_respects_login_override() {
        let dir = std::env::temp_dir().join(format!("ctools-agy-{}", uuid::Uuid::new_v4()));
        let marker = dir.join("antigravity-unified-session");
        let active = |value| LoginKind::active(&marker, unified_enabled(value)).unwrap();
        assert_eq!(active(""), LoginKind::Legacy);
        LoginKind::Unified.activate(&marker).unwrap();
        assert_eq!(fs::metadata(&marker).unwrap().len(), 0);
        for value in ["", "1", "TRUE", "on"] {
            assert_eq!(active(value), LoginKind::Unified);
        }
        for value in ["0", "false", "off"] {
            assert_eq!(active(value), LoginKind::Legacy);
        }
        LoginKind::Legacy.activate(&marker).unwrap();
        assert_eq!(active("true"), LoginKind::Legacy);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn inactive_login_is_saved_without_replacing_a_refreshed_account() {
        let mut store = AgyStore::default();
        let fresh = credential("a@example.com", "new");
        upsert(&mut store, fresh.clone(), Some("work".into())).unwrap();
        save_untracked(&mut store, &credential("A@example.com", "old")).unwrap();
        save_untracked(&mut store, &credential("b@example.com", "other")).unwrap();
        assert_eq!(store.accounts.len(), 2);
        assert_eq!(store.accounts[0].credential, fresh);
        assert_eq!(store.accounts[0].label, "work");
        assert_eq!(store.accounts[1].email, "b@example.com");
    }

    #[test]
    fn reads_email_from_go_keyring_and_plain_credentials() {
        assert_eq!(
            credential_email(&credential("a@example.com", "t")).unwrap(),
            "a@example.com"
        );
        assert_eq!(
            credential_email(r#"{"id_token_email":"b@example.com"}"#).unwrap(),
            "b@example.com"
        );
        assert!(credential_email(r#"{"token":{}}"#).is_err());
    }

    #[test]
    fn credential_files_are_stored_in_keychain_encoding() {
        let dir = std::env::temp_dir().join(format!("ctools-agy-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let encoded = credential("c@example.com", "t");
        let plain = String::from_utf8(
            STANDARD
                .decode(encoded.strip_prefix(KEYRING_PREFIX).unwrap())
                .unwrap(),
        )
        .unwrap();
        fs::write(dir.join("plain"), format!("{plain}\n")).unwrap();
        fs::write(dir.join("encoded"), &encoded).unwrap();
        assert_eq!(read_credential_file(&dir.join("plain")).unwrap(), encoded);
        assert_eq!(read_credential_file(&dir.join("encoded")).unwrap(), encoded);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn upsert_refreshes_the_same_email_and_keeps_its_label() {
        let mut store = AgyStore::default();
        upsert(
            &mut store,
            credential("A@example.com", "old"),
            Some("work".into()),
        )
        .unwrap();
        let index = upsert(&mut store, credential("a@example.com", "new"), None).unwrap();
        assert_eq!(index, 0);
        assert_eq!(store.accounts.len(), 1);
        assert_eq!(store.accounts[0].label, "work");
        assert_eq!(
            store.accounts[0].credential,
            credential("a@example.com", "new")
        );
        upsert(&mut store, credential("b@example.com", "t"), None).unwrap();
        assert_eq!(store.accounts[1].label, "b@example.com");
    }

    #[test]
    fn resolves_index_label_email_and_rejects_ambiguous_refs() {
        let mut store = AgyStore::default();
        upsert(
            &mut store,
            credential("alpha@example.com", "t"),
            Some("work".into()),
        )
        .unwrap();
        upsert(
            &mut store,
            credential("beta@example.com", "t"),
            Some("personal".into()),
        )
        .unwrap();
        assert_eq!(resolve(&store, "2").unwrap(), 1);
        assert_eq!(resolve(&store, "WORK").unwrap(), 0);
        assert_eq!(resolve(&store, "beta").unwrap(), 1);
        assert!(resolve(&store, "example.com")
            .unwrap_err()
            .contains("不唯一"));
        assert!(resolve(&store, "missing").unwrap_err().contains("找不到"));
    }
}
