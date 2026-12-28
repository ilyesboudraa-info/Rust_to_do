//! Minimal client for the Focus To-Do account, group, discussion and score endpoints.
//!
//! This mirrors the requests the official Focus To-Do browser extension makes
//! (session tokens are passed as form/query fields instead of cookies). The
//! service is unofficial and may change without notice.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use serde::Deserialize;
use serde::de::Deserializer;
use serde_json::Value;

use crate::model::FocusAccount;

pub const PRIMARY_BASE: &str = "https://www.focustodo.net/";
pub const FALLBACK_BASE: &str = "https://app.hk1.focustodo.net/";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Rust-To-Do/0.1";

#[derive(Clone, Debug)]
pub struct ApiError {
    pub message: String,
    pub session_expired: bool,
}

impl ApiError {
    fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), session_expired: false }
    }

    fn expired() -> Self {
        Self {
            message: "Your Focus To-Do session has expired. Sign out and sign in again.".to_owned(),
            session_expired: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Wire types (lenient: unknown fields ignored, missing fields defaulted)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StatusResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LoginResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    acct: String,
    pid: String,
    uid: String,
    name: String,
    #[serde(rename = "jsessionId")]
    jsession_id: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct NameResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct GroupsResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    groups: Vec<GroupInfo>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct IdsResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    ids: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SyncResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    users: Vec<GroupUser>,
    group: Option<GroupInfo>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GroupInfo {
    pub id: String,
    pub name: String,
    pub profile: String,
    #[serde(rename = "memberNum", deserialize_with = "de_u64")]
    pub member_num: u64,
    #[serde(rename = "totalPomodoroTime", deserialize_with = "de_u64")]
    pub total_pomodoro_time: u64,
    #[serde(rename = "leaderId")]
    pub leader_id: String,
    #[serde(rename = "creationDate", deserialize_with = "de_u64")]
    pub creation_date: u64,
    pub hidden: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GroupUser {
    pub id: String,
    pub name: String,
    #[serde(rename = "todayPomodoroTime", deserialize_with = "de_u64")]
    pub today_secs: u64,
    #[serde(rename = "weekPomodoroTime", deserialize_with = "de_u64")]
    pub week_secs: u64,
    #[serde(rename = "focusEndDate", default, deserialize_with = "de_opt_i64")]
    pub focus_end_ms: Option<i64>,
    #[serde(rename = "pomodoroTimeUpdatedDate", default, deserialize_with = "de_opt_i64")]
    pub updated_ms: Option<i64>,
}

pub struct GroupSync {
    pub users: Vec<GroupUser>,
    pub group: Option<GroupInfo>,
}

/// One message of a group discussion, exactly as returned by
/// `GET v62/group/message` (names are base64-encoded by the service).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatMessage {
    pub id: String,
    #[serde(rename = "groupId")]
    pub group_id: String,
    #[serde(rename = "userId")]
    pub user_id: String,
    pub username: String,
    pub content: String,
    #[serde(rename = "parentId")]
    pub parent_id: String,
    #[serde(rename = "replyMessageId")]
    pub reply_message_id: String,
    #[serde(rename = "replyUserId")]
    pub reply_user_id: String,
    #[serde(rename = "replyUsername")]
    pub reply_username: String,
    #[serde(rename = "dislikeNum", deserialize_with = "de_u64")]
    pub dislike_num: u64,
    #[serde(rename = "creationDate", deserialize_with = "de_u64")]
    pub creation_date: u64,
}

impl ChatMessage {
    /// True when this message is an answer inside another message's thread.
    pub fn is_reply(&self) -> bool {
        !self.parent_id.trim().is_empty()
    }

    /// Decoded display name of the sender ("Unknown member" if missing).
    pub fn author(&self) -> String {
        decode_display_name(&self.username).unwrap_or_else(|| "Unknown member".to_owned())
    }

    /// Decoded display name of the member this message answers, if any.
    pub fn reply_author(&self) -> Option<String> {
        decode_display_name(&self.reply_username)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MessagesResp {
    status: i64,
    #[serde(rename = "errMsg")]
    err_msg: Option<String>,
    #[serde(default, deserialize_with = "de_opt_i64")]
    timestamp: Option<i64>,
    #[serde(default, deserialize_with = "de_messages")]
    messages: Vec<ChatMessage>,
}

/// Result of a group discussion sync: new messages plus the cursor to send
/// on the next poll.
pub struct GroupChatPage {
    pub messages: Vec<ChatMessage>,
    pub timestamp: i64,
}

pub struct RenameOutcome {
    pub name: String,
    pub name_b64: String,
}

// ---------------------------------------------------------------------------
// Lenient number deserializers
// ---------------------------------------------------------------------------

fn value_to_u64(value: Value) -> u64 {
    match value {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f.max(0.0) as u64))
            .unwrap_or(0),
        Value::String(s) => {
            let t = s.trim();
            t.parse::<u64>()
                .or_else(|_| t.parse::<f64>().map(|f| f.max(0.0) as u64))
                .unwrap_or(0)
        }
        _ => 0,
    }
}

fn value_to_i64(value: Value) -> i64 {
    match value {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f as i64))
            .unwrap_or(0),
        Value::String(s) => s.trim().parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn de_u64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    Ok(value_to_u64(Value::deserialize(deserializer)?))
}

fn de_opt_i64<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i64>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(None),
        other => Ok(Some(value_to_i64(other))),
    }
}

/// Parses the message list entry by entry so one malformed message can never
/// hide the rest of the discussion.
fn de_messages<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<ChatMessage>, D::Error> {
    let values = Vec::<Value>::deserialize(deserializer).unwrap_or_default();
    Ok(values
        .into_iter()
        .filter_map(|value| serde_json::from_value::<ChatMessage>(value).ok())
        .collect())
}

// ---------------------------------------------------------------------------
// Encoding + HTTP plumbing
// ---------------------------------------------------------------------------

fn urlencode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn encode_form<S: AsRef<str>>(pairs: &[(S, S)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k.as_ref()), urlencode(v.as_ref())))
        .collect::<Vec<_>>()
        .join("&")
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let mut builder = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT);
        // ureq's `native-tls` feature is only an adapter; the connector has to be
        // handed to the agent explicitly or every HTTPS call fails with
        // "no TLS backend is configured". native-tls uses the OS trust store
        // (Schannel on Windows), which is what the Focus To-Do servers expect.
        match ureq::native_tls::TlsConnector::new() {
            Ok(connector) => builder = builder.tls_connector(std::sync::Arc::new(connector)),
            Err(err) => eprintln!("Rust-To-Do groups: could not initialise TLS: {err}"),
        }
        builder.build()
    })
}

#[derive(Clone, Copy)]
enum Verb {
    Get,
    Post,
}

fn call<S: AsRef<str>>(verb: Verb, path: &str, form: &[(S, S)]) -> Result<String, ApiError> {
    let encoded = encode_form(form);
    let mut last_problem = String::new();
    for base in [PRIMARY_BASE, FALLBACK_BASE] {
        let url = format!("{base}{path}");
        let response = match verb {
            Verb::Get => {
                let full = if encoded.is_empty() { url } else { format!("{url}?{encoded}") };
                agent().get(&full).set("Accept", "application/json").call()
            }
            Verb::Post => agent()
                .post(&url)
                .set("Accept", "application/json")
                .set("Content-Type", "application/x-www-form-urlencoded; charset=utf-8")
                .send_string(&encoded),
        };
        match response {
            Ok(resp) => {
                return resp
                    .into_string()
                    .map_err(|_| ApiError::new("Could not read the reply from Focus To-Do. Please try again."));
            }
            Err(ureq::Error::Status(code, resp)) => {
                let _ = resp.into_string();
                last_problem = format!("HTTP {code}");
                if code >= 500 {
                    // Server-side hiccup: try the fallback host before giving up.
                    continue;
                }
                return Err(ApiError::new(format!("Focus To-Do rejected the request (HTTP {code}).")));
            }
            Err(ureq::Error::Transport(err)) => {
                last_problem = err.to_string();
            }
        }
    }
    eprintln!("Rust-To-Do groups: {path} failed: {last_problem}");
    if last_problem.starts_with("HTTP 5") {
        Err(ApiError::new("Focus To-Do is having trouble right now. Please try again in a moment."))
    } else {
        Err(ApiError::new("Could not reach Focus To-Do. Check your internet connection and try again."))
    }
}

fn parse<T: for<'de> Deserialize<'de> + Default>(body: &str, what: &str) -> Result<T, ApiError> {
    serde_json::from_str::<T>(body).map_err(|err| {
        eprintln!("Rust-To-Do groups: unexpected {what} reply: {err}");
        ApiError::new("Focus To-Do sent an unexpected reply. Please try again.")
    })
}

fn decode_name(encoded: &str) -> Option<String> {
    let cleaned: String = encoded.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return None;
    }
    let normalized = cleaned.replace('-', "+").replace('_', "/");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(normalized.as_bytes())
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(normalized.trim_end_matches('=').as_bytes()))
        .ok()?;
    String::from_utf8(bytes).ok()
}

fn encode_name(name: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(name.as_bytes())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Best-effort `%XX` decoder (leaves stray `%` characters untouched).
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Mirrors the official client's `encodeToURL` helper: like
/// `encodeURIComponent`, except spaces become `+` and `=`, `+`, `/` are kept
/// literal (so base64 name tokens survive the trip through the form body).
fn url_encode_name(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len() + 8);
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*'
            | b'\'' | b'(' | b')' => out.push(b as char),
            b' ' => out.push('+'),
            b'=' | b'+' | b'/' => out.push(b as char),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0x0F) as usize] as char);
            }
        }
    }
    out
}

/// Decodes the display names used in chat payloads (base64, possibly URL
/// encoded by the Android client), falling back to the raw value if the
/// service ever returns a plain name.
fn decode_display_name(encoded: &str) -> Option<String> {
    let raw = encoded.trim();
    if raw.is_empty() {
        return None;
    }
    let mut candidates: Vec<String> = vec![raw.to_owned()];
    if raw.contains('%') {
        if let Some(decoded) = percent_decode(raw) {
            if !candidates.contains(&decoded) {
                candidates.push(decoded);
            }
        }
    }
    if raw.contains('+') {
        let plus_as_space = raw.replace('+', " ");
        if let Some(decoded) = percent_decode(&plus_as_space) {
            if !candidates.contains(&decoded) {
                candidates.push(decoded);
            }
        }
    }
    for candidate in &candidates {
        if let Some(decoded) = decode_name(candidate) {
            let trimmed = decoded.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_owned());
            }
        }
    }
    // Not base64: show the (possibly URL-decoded) plain name.
    candidates
        .last()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn login_error(err_msg: Option<&str>) -> ApiError {
    let raw = err_msg.unwrap_or("").trim();
    let message = match raw {
        "err_acct_not_exist" => "No Focus To-Do account exists for that email.".to_owned(),
        "err_acct_or_pwd" | "err_pwd" => "Incorrect email or password. Please try again.".to_owned(),
        "err_acct_format" => "Please enter a valid email address.".to_owned(),
        "err_network_not_available" => "Could not connect to Focus To-Do.".to_owned(),
        "" => "Sign in failed. Check your email and password and try again.".to_owned(),
        other => format!("Focus To-Do: {other}"),
    };
    ApiError::new(message)
}

fn status_error(status: i64, err_msg: Option<&str>, fallback: &str) -> ApiError {
    let raw = err_msg.unwrap_or("").trim();
    if raw.is_empty() {
        return if status == 2 { ApiError::expired() } else { ApiError::new(fallback) };
    }
    let message = match raw {
        "err_acct_or_pwd" | "err_pwd" => "Incorrect email or password. Please try again.".to_owned(),
        "err_network_not_available" => "Could not connect to Focus To-Do.".to_owned(),
        other => format!("Focus To-Do: {other}"),
    };
    ApiError::new(message)
}

fn pseudo_uuid() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    fn mix(mut x: u64) -> u64 {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        x ^ (x >> 33)
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id() as u64;
    let a = mix(nanos ^ count.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (pid << 32));
    let b = mix(nanos.rotate_left(29) ^ (count << 7) ^ (pid << 13) ^ 0xA5A5_5A5A_1234_5678);
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (a & 0xFFFF_FFFF) as u32,
        ((a >> 32) & 0xFFFF) as u16,
        ((a >> 48) & 0x0FFF) as u16,
        ((b & 0x3FFF) as u16) | 0x8000,
        (b >> 12) & 0xFFFF_FFFF_FFFF
    )
}

fn session_form<'a>(account: &'a FocusAccount) -> Vec<(&'static str, &'a str)> {
    vec![
        ("acct", account.acct.as_str()),
        ("pid", account.pid.as_str()),
        ("uid", account.uid.as_str()),
    ]
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

pub fn login(email: &str, password: &str) -> Result<FocusAccount, ApiError> {
    let body = call(
        Verb::Post,
        "v63/user/login",
        &[("account", email), ("password", password), ("client", "chrome")],
    )?;
    let resp: LoginResp = parse(&body, "sign-in")?;
    if resp.status != 0 {
        return Err(login_error(resp.err_msg.as_deref()));
    }
    if resp.acct.is_empty() || resp.uid.is_empty() {
        return Err(ApiError::new("Sign in nearly worked, but Focus To-Do didn't return a session. Please try again."));
    }
    let name = decode_name(&resp.name).unwrap_or_else(|| email.to_owned());
    let name_b64 = if resp.name.trim().is_empty() { encode_name(&name) } else { resp.name };
    Ok(FocusAccount {
        email: email.to_owned(),
        acct: resp.acct,
        pid: resp.pid,
        uid: resp.uid,
        name,
        name_b64,
        jsession: resp.jsession_id,
        client_id: format!("chrome-{}", pseudo_uuid()),
        pending_secs: 0,
    })
}

pub fn update_username(account: &FocusAccount, new_name: &str) -> Result<RenameOutcome, ApiError> {
    let body = call(
        Verb::Post,
        "v63/user",
        &[
            ("username", new_name),
            ("acct", account.acct.as_str()),
            ("name", account.name_b64.as_str()),
            ("pid", account.pid.as_str()),
            ("uid", account.uid.as_str()),
            ("clientId", account.client_id.as_str()),
        ],
    )?;
    let resp: NameResp = parse(&body, "name update")?;
    if resp.status != 0 {
        return Err(status_error(
            resp.status,
            resp.err_msg.as_deref(),
            "Focus To-Do didn't accept that display name. Try a different one.",
        ));
    }
    let name_b64 = if resp.name.trim().is_empty() { encode_name(new_name) } else { resp.name };
    let name = decode_name(&name_b64).unwrap_or_else(|| new_name.to_owned());
    Ok(RenameOutcome { name, name_b64 })
}

pub fn my_groups(account: &FocusAccount) -> Result<Vec<GroupInfo>, ApiError> {
    let body = call(Verb::Get, "v66/user/groups", &session_form(account))?;
    let resp: GroupsResp = parse(&body, "groups")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not load your groups."));
    }
    Ok(resp.groups)
}

pub fn group_sync(account: &FocusAccount, group_id: &str) -> Result<GroupSync, ApiError> {
    let body = call(
        Verb::Get,
        "v61/group/sync",
        &[
            ("id", group_id),
            ("timestamp", "0"),
            ("acct", account.acct.as_str()),
            ("pid", account.pid.as_str()),
            ("uid", account.uid.as_str()),
        ],
    )?;
    let resp: SyncResp = parse(&body, "leaderboard")?;
    if resp.status != 0 {
        return Err(status_error(
            resp.status,
            resp.err_msg.as_deref(),
            "Could not load this group's leaderboard.",
        ));
    }
    Ok(GroupSync { users: resp.users, group: resp.group })
}

pub fn join_group(account: &FocusAccount, code: &str) -> Result<(), ApiError> {
    let ids = format!("[\"{}\"]", account.uid.replace('"', ""));
    let body = call(
        Verb::Post,
        "v66/group/member",
        &[
            ("id", code),
            ("in", ids.as_str()),
            ("uid", account.uid.as_str()),
            ("pid", account.pid.as_str()),
            ("acct", account.acct.as_str()),
        ],
    )?;
    let resp: StatusResp = parse(&body, "join")?;
    match resp.status {
        0 => Ok(()),
        -1 => Err(ApiError::new(format!("No group exists with the code {code}. Double-check the code with its owner."))),
        -2 => Err(ApiError::new("That group is full and isn't accepting new members.")),
        _ => Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not join that group. Please try again.")),
    }
}

pub fn leave_group(account: &FocusAccount, group_id: &str) -> Result<(), ApiError> {
    let ids = format!("[\"{}\"]", account.uid.replace('"', ""));
    let body = call(
        Verb::Post,
        "v66/group/member",
        &[
            ("acct", account.acct.as_str()),
            ("uid", account.uid.as_str()),
            ("pid", account.pid.as_str()),
            ("id", group_id),
            ("out", ids.as_str()),
        ],
    )?;
    let resp: StatusResp = parse(&body, "leave")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not leave the group. Please try again."));
    }
    Ok(())
}

pub fn recommended_ids(account: &FocusAccount) -> Result<Vec<String>, ApiError> {
    let body = call(
        Verb::Get,
        "v61/group/more",
        &[
            ("countryCode", "US"),
            ("acct", account.acct.as_str()),
            ("pid", account.pid.as_str()),
            ("uid", account.uid.as_str()),
        ],
    )?;
    let resp: IdsResp = parse(&body, "recommendations")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not load recommended groups."));
    }
    Ok(resp.ids)
}

pub fn groups_by_ids(account: &FocusAccount, ids: &[String]) -> Result<Vec<GroupInfo>, ApiError> {
    let include = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_owned());
    let body = call(
        Verb::Get,
        "v66/group",
        &[
            ("includeAvatar", include.as_str()),
            ("acct", account.acct.as_str()),
            ("pid", account.pid.as_str()),
            ("uid", account.uid.as_str()),
        ],
    )?;
    let resp: GroupsResp = parse(&body, "recommended groups")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not load recommended groups."));
    }
    Ok(resp.groups)
}

/// Fetches group messages created after `since_ms`. Focus To-Do keeps roughly
/// the last 14 days, so callers pass `now - 14 days` for a first load and the
/// returned [`GroupChatPage::timestamp`] for later incremental polls.
pub fn group_messages(account: &FocusAccount, group_id: &str, since_ms: i64) -> Result<GroupChatPage, ApiError> {
    let since = since_ms.to_string();
    let body = call(
        Verb::Get,
        "v62/group/message",
        &[
            ("groupId", group_id),
            ("timestamp", since.as_str()),
            ("acct", account.acct.as_str()),
            ("pid", account.pid.as_str()),
            ("uid", account.uid.as_str()),
        ],
    )?;
    let resp: MessagesResp = parse(&body, "group messages")?;
    if resp.status != 0 {
        return Err(status_error(
            resp.status,
            resp.err_msg.as_deref(),
            "Could not load the group discussion.",
        ));
    }
    Ok(GroupChatPage {
        messages: resp.messages,
        timestamp: resp.timestamp.unwrap_or(0),
    })
}

/// Form fields of a `POST v62/group/message` request, matching the official
/// client: `username` is the account's base64 name token in `encodeToURL`
/// form, and replies reference both the thread root (`parentId`) and the
/// exact message they answer (`replyMessageId`).
fn message_form(
    account: &FocusAccount,
    group_id: &str,
    content: &str,
    reply_to: Option<&ChatMessage>,
) -> Vec<(String, String)> {
    let fallback_name;
    let name_token = if account.name_b64.trim().is_empty() {
        fallback_name = encode_name(&account.name);
        fallback_name.as_str()
    } else {
        account.name_b64.as_str()
    };
    let (parent, reply_mid, reply_uid, reply_uname) = match reply_to {
        Some(m) => (
            if m.is_reply() { m.parent_id.as_str() } else { m.id.as_str() },
            m.id.as_str(),
            m.user_id.as_str(),
            url_encode_name(&m.username),
        ),
        None => ("", "", "", String::new()),
    };
    vec![
        ("groupId".to_owned(), group_id.to_owned()),
        ("content".to_owned(), content.to_owned()),
        ("username".to_owned(), url_encode_name(name_token)),
        ("parentId".to_owned(), parent.to_owned()),
        ("replyMessageId".to_owned(), reply_mid.to_owned()),
        ("replyUserId".to_owned(), reply_uid.to_owned()),
        ("replyUsername".to_owned(), reply_uname),
        ("acct".to_owned(), account.acct.clone()),
        ("pid".to_owned(), account.pid.clone()),
        ("uid".to_owned(), account.uid.clone()),
    ]
}

/// Posts a message to a group discussion. When `reply_to` is given the
/// message is attached to that message's thread (or to its parent thread when
/// answering a reply, like the official client does).
pub fn send_group_message(
    account: &FocusAccount,
    group_id: &str,
    content: &str,
    reply_to: Option<&ChatMessage>,
) -> Result<(), ApiError> {
    let form = message_form(account, group_id, content, reply_to);
    let body = call(Verb::Post, "v62/group/message", &form)?;
    let resp: StatusResp = parse(&body, "message send")?;
    if resp.status != 0 {
        return Err(status_error(
            resp.status,
            resp.err_msg.as_deref(),
            "Focus To-Do didn't accept your message. Please try again.",
        ));
    }
    Ok(())
}

pub fn upload_pomodoro_time(
    account: &FocusAccount,
    today_secs: u64,
    week_secs: u64,
    increment_secs: u64,
) -> Result<(), ApiError> {
    let info = format!("{{\"today\":{today_secs},\"week\":{week_secs},\"increment\":{increment_secs}}}");
    let body = call(
        Verb::Post,
        "v63/user",
        &[("acct", account.acct.as_str()), ("pomodoroTimeInfo", info.as_str())],
    )?;
    let resp: StatusResp = parse(&body, "score upload")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Focus To-Do didn't accept the score update."));
    }
    Ok(())
}

pub fn upload_focus_state(account: &FocusAccount, focus_end_ms: i64) -> Result<(), ApiError> {
    let end = focus_end_ms.to_string();
    let body = call(
        Verb::Post,
        "v61/user",
        &[("focusEndDate", end.as_str()), ("acct", account.acct.as_str())],
    )?;
    let resp: StatusResp = parse(&body, "focus state")?;
    if resp.status != 0 {
        return Err(status_error(resp.status, resp.err_msg.as_deref(), "Could not update your focus status."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_forms_like_browsers() {
        assert_eq!(urlencode("a b+c&d"), "a%20b%2Bc%26d");
        assert_eq!(urlencode("[\"uid-1\"]"), "%5B%22uid-1%22%5D");
        assert_eq!(encode_form(&[("k", "v")]), "k=v");
    }

    #[test]
    fn name_round_trip() {
        let b64 = encode_name("Rust-To-Do");
        assert_eq!(decode_name(&b64).as_deref(), Some("Rust-To-Do"));
        assert_eq!(decode_name("UnVzdC1Uby1Ebw==").as_deref(), Some("Rust-To-Do"));
        assert_eq!(decode_name(""), None);
    }

    #[test]
    fn chat_messages_parse_leniently_and_decode_names() {
        // Mirrors the real `v62/group/message` payload: numeric creation dates,
        // extra/missing optional fields, base64 display names.
        let json = r#"{
            "status": 0,
            "timestamp": 1798367780463,
            "messages": [
                {
                    "id": "m-1", "groupId": "3VWOR", "userId": "u-1",
                    "username": "UnVzdC1Uby1Ebw==", "content": "Hello group 👋",
                    "parentId": "", "replyMessageId": "", "replyUserId": "",
                    "replyUsername": "", "dislikeNum": 0, "creationDate": 1797763454458,
                    "unexpected": true
                },
                {
                    "id": "m-2", "groupId": "3VWOR", "userId": "u-2",
                    "username": "TGVzIGFtaXM=", "content": "Hi!",
                    "parentId": "m-1", "replyMessageId": "m-1", "replyUserId": "u-1",
                    "replyUsername": "UnVzdC1Uby1Ebw==", "creationDate": "1797763999000"
                },
                "not a message object",
                { "id": "m-3" }
            ]
        }"#;
        let resp: MessagesResp = serde_json::from_str(json).expect("payload must parse");
        assert_eq!(resp.status, 0);
        assert_eq!(resp.timestamp, Some(1798367780463));
        assert_eq!(resp.messages.len(), 3);

        let root = &resp.messages[0];
        assert_eq!(root.author(), "Rust-To-Do");
        assert!(!root.is_reply());
        assert_eq!(root.reply_author(), None);
        assert_eq!(root.content, "Hello group 👋");

        let reply = &resp.messages[1];
        assert_eq!(reply.author(), "Les amis");
        assert!(reply.is_reply());
        assert_eq!(reply.reply_author().as_deref(), Some("Rust-To-Do"));
        assert_eq!(reply.creation_date, 1797763999000);
        assert_eq!(reply.dislike_num, 0);

        let sparse = &resp.messages[2];
        assert_eq!(sparse.content, "");
        assert_eq!(sparse.creation_date, 0);
        assert_eq!(sparse.author(), "Unknown member");
        assert!(!sparse.is_reply());
    }

    #[test]
    fn plain_chat_names_are_kept_when_not_base64() {
        assert_eq!(decode_display_name("  Amina  ").as_deref(), Some("Amina"));
        assert_eq!(decode_display_name("Amina B").as_deref(), Some("Amina B"));
        assert_eq!(decode_display_name("   "), None);
        assert_eq!(decode_display_name("8.21.24").as_deref(), Some("8.21.24"));
    }

    #[test]
    fn chat_names_decode_url_encoded_unicode_and_keep_plus_tokens() {
        // Real names seen in `v62/group/message`: unicode base64 tokens.
        let _ = "SVNTQU0gWU9VTlNJ"; // "ISSAM YOUNSI" (ASCII base64)
        let amina = encode_name("Amina ☕");
        assert!(amina.contains('=') || amina.len() % 4 == 0);
        assert_eq!(decode_display_name(&amina).as_deref(), Some("Amina ☕"));
        assert_eq!(decode_display_name(&url_encode_name(&amina)).as_deref(), Some("Amina ☕"));
        // `+` inside a raw base64 token must not be turned into a space.
        let with_plus = "8J+kjdiz2YrZhdin";
        assert_eq!(decode_display_name(with_plus).as_deref(), Some("🤍سيما"));
        // Percent-encoded form (Android client) still decodes.
        assert_eq!(decode_display_name("Amina%20B").as_deref(), Some("Amina B"));
        // Unknown/garbage tokens are shown verbatim instead of vanishing.
        assert_eq!(decode_display_name("~?~").as_deref(), Some("~?~"));
    }

    #[test]
    fn chat_post_form_matches_the_official_client() {
        let account = FocusAccount {
            acct: "acct-1".to_owned(),
            pid: "pid-1".to_owned(),
            uid: "uid-me".to_owned(),
            name: "Amina ☕".to_owned(),
            name_b64: encode_name("Amina ☕"),
            ..Default::default()
        };
        // Top-level message: empty reply fields, encoded name token.
        let form = message_form(&account, "3VWOR", "Hello group", None);
        let get = |k: &str| form.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!(get("groupId"), "3VWOR");
        assert_eq!(get("content"), "Hello group");
        assert_eq!(get("acct"), "acct-1");
        assert_eq!(get("pid"), "pid-1");
        assert_eq!(get("uid"), "uid-me");
        assert_eq!(get("username"), url_encode_name(&account.name_b64));
        assert_eq!(get("parentId"), "");
        assert_eq!(get("replyMessageId"), "");
        assert_eq!(get("replyUserId"), "");
        assert_eq!(get("replyUsername"), "");

        // Answering a top-level message: parentId = its own id.
        let parent = ChatMessage {
            id: "m-root".to_owned(),
            user_id: "uid-2".to_owned(),
            username: encode_name("Amina ☕"),
            ..Default::default()
        };
        let form = message_form(&account, "3VWOR", "Hi!", Some(&parent));
        let get = |k: &str| form.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!(get("parentId"), "m-root");
        assert_eq!(get("replyMessageId"), "m-root");
        assert_eq!(get("replyUserId"), "uid-2");
        assert_eq!(get("replyUsername"), url_encode_name(&parent.username));

        // Answering a reply: parentId stays the thread root, replyMessageId is the reply.
        let reply = ChatMessage {
            id: "m-reply".to_owned(),
            user_id: "uid-3".to_owned(),
            username: encode_name("Rust-To-Do"),
            parent_id: "m-root".to_owned(),
            reply_message_id: "m-root".to_owned(),
            ..Default::default()
        };
        let form = message_form(&account, "3VWOR", "Thanks!", Some(&reply));
        let get = |k: &str| form.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!(get("parentId"), "m-root");
        assert_eq!(get("replyMessageId"), "m-reply");
        assert_eq!(get("replyUserId"), "uid-3");
        assert_eq!(get("replyUsername"), url_encode_name(&reply.username));
    }

    #[test]
    fn url_encoding_name_tokens_mirrors_encode_to_url() {
        assert_eq!(url_encode_name("UnVzdC1Uby1Ebw=="), "UnVzdC1Uby1Ebw==");
        assert_eq!(url_encode_name("ab+cd/ef"), "ab+cd/ef");
        assert_eq!(url_encode_name("a b"), "a+b");
        assert_eq!(url_encode_name("a&b"), "a%26b");
    }
}
