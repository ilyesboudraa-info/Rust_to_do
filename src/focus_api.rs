//! Minimal client for the Focus To-Do account, group and score endpoints.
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

fn encode_form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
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

fn call(verb: Verb, path: &str, form: &[(&str, &str)]) -> Result<String, ApiError> {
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
}
