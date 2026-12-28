//! Runtime glue for the Focus To-Do Groups feature: background requests,
//! state transitions, score uploads, focus-presence updates and the group
//! discussion (chat) sync.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, TimeZone, Weekday};
use eframe::egui;

use crate::app::{FocusTodoApp, Tab};
use crate::focus_api::{self as api, ApiError, ChatMessage, GroupInfo, GroupUser};
use crate::model::{self, FocusAccount, Mode};

/// The display name this app offers to set on the Focus To-Do account.
pub const TARGET_NAME: &str = "Rust-To-Do";
/// Focus To-Do lets one account be in at most three groups.
pub const MAX_GROUPS: usize = 3;
const DISCOVER_BATCH: usize = 3;

/// Longest message Focus To-Do accepts, in characters.
pub const CHAT_MAX_CHARS: usize = 500;
/// Most recent top-level threads shown in the discussion card.
pub const CHAT_THREAD_LIMIT: usize = 40;
/// Focus To-Do keeps roughly the last 14 days of group messages.
pub const CHAT_WINDOW_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// How often the open discussion polls for new messages.
const CHAT_POLL: Duration = Duration::from_secs(12);
/// Retry delay after a failed poll, so a broken connection is not hammered.
const CHAT_RETRY: Duration = Duration::from_secs(6);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
}

impl Notice {
    pub fn success(text: impl Into<String>) -> Self {
        Self { kind: NoticeKind::Success, text: text.into() }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self { kind: NoticeKind::Error, text: text.into() }
    }
    pub fn info(text: impl Into<String>) -> Self {
        Self { kind: NoticeKind::Info, text: text.into() }
    }
}

pub struct GroupDetail {
    pub id: String,
    pub group: Option<GroupInfo>,
    pub users: Vec<GroupUser>,
    pub fetched_at: Instant,
    pub loading: bool,
    pub error: Option<String>,
    /// Matches the request generation so stale responses are ignored.
    req_gen: u64,
}

/// Group discussion (chat) state for the currently open group.
pub struct ChatRt {
    /// Group the loaded messages belong to (`None` when no group is open).
    pub group_id: Option<String>,
    pub messages: Vec<ChatMessage>,
    /// Incremental sync cursor returned by Focus To-Do.
    cursor: Option<i64>,
    /// True once the first sync of this group succeeded.
    pub loaded: bool,
    pub loading: bool,
    /// Last sync error (shown instead of / above the thread list).
    pub error: Option<String>,
    pub last_ok: Option<Instant>,
    last_attempt: Option<Instant>,
    pub sending: bool,
    pub send_error: Option<String>,
    /// Message the next sent message answers, if any.
    pub reply_to: Option<ChatMessage>,
    pub draft: String,
    /// Bumped whenever the open group changes so stale replies are dropped.
    generation: u64,
}

impl Default for ChatRt {
    fn default() -> Self {
        Self {
            group_id: None,
            messages: Vec::new(),
            cursor: None,
            loaded: false,
            loading: false,
            error: None,
            last_ok: None,
            last_attempt: None,
            sending: false,
            send_error: None,
            reply_to: None,
            draft: String::new(),
            generation: 0,
        }
    }
}

impl ChatRt {
    /// Switches the chat to `group_id` (or to no group) and drops old state.
    fn open(&mut self, group_id: Option<&str>) {
        let draft = if group_id.is_some() { std::mem::take(&mut self.draft) } else { String::new() };
        *self = Self {
            generation: self.generation.wrapping_add(1),
            group_id: group_id.map(str::to_owned),
            draft,
            ..Self::default()
        };
    }
}

pub struct GroupRt {
    tx: Sender<GroupMsg>,
    rx: Receiver<GroupMsg>,

    // Open group's discussion
    pub chat: ChatRt,

    // Form inputs
    pub email_input: String,
    pub password_input: String,
    pub name_input: String,
    pub join_input: String,

    // Joined groups
    pub my_groups: Vec<GroupInfo>,
    pub my_groups_loaded: bool,
    pub groups_error: Option<String>,
    pub groups_pending: bool,
    groups_refetch: bool,
    selection_fresh: bool,

    // Selected group leaderboard
    pub detail: Option<GroupDetail>,
    detail_gen: u64,

    // Recommendations
    pub discover_pool: Vec<String>,
    pub discover: Vec<GroupInfo>,
    pub discover_loaded: bool,
    pub discover_error: Option<String>,
    pub discover_pending: bool,
    discover_for: Option<String>,

    // Pending flags / targets
    pub login_pending: bool,
    login_seq: u64,
    pub rename_pending: bool,
    pub join_pending: bool,
    pub join_target: Option<String>,
    pub leave_pending: bool,
    pub upload_pending: bool,
    pub confirm_leave: bool,
    pub leave_error: Option<String>,

    // Inline notices
    pub auth_notice: Option<Notice>,
    pub account_notice: Option<Notice>,
    pub join_notice: Option<Notice>,
    pub page_notice: Option<Notice>,

    last_upload_attempt: Option<Instant>,
}

impl GroupRt {
    pub fn new(account: Option<&FocusAccount>) -> Self {
        let account = account.filter(|a| a.is_valid());
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            chat: ChatRt::default(),
            email_input: account.map(|a| a.email.clone()).unwrap_or_default(),
            password_input: String::new(),
            name_input: default_name_input(account),
            join_input: String::new(),
            my_groups: Vec::new(),
            my_groups_loaded: false,
            groups_error: None,
            groups_pending: false,
            groups_refetch: false,
            selection_fresh: false,
            detail: None,
            detail_gen: 0,
            discover_pool: Vec::new(),
            discover: Vec::new(),
            discover_loaded: false,
            discover_error: None,
            discover_pending: false,
            discover_for: None,
            login_pending: false,
            login_seq: 0,
            rename_pending: false,
            join_pending: false,
            join_target: None,
            leave_pending: false,
            upload_pending: false,
            confirm_leave: false,
            leave_error: None,
            auth_notice: None,
            account_notice: None,
            join_notice: None,
            page_notice: None,
            last_upload_attempt: None,
        }
    }
}

fn default_name_input(account: Option<&FocusAccount>) -> String {
    match account {
        Some(acc) if acc.name.eq_ignore_ascii_case(TARGET_NAME) => acc.name.clone(),
        _ => TARGET_NAME.to_owned(),
    }
}

enum GroupMsg {
    Login { seq: u64, result: Result<FocusAccount, ApiError> },
    Rename { uid: String, result: Result<api::RenameOutcome, ApiError> },
    MyGroups { uid: String, result: Result<Vec<GroupInfo>, ApiError> },
    Detail { id: String, generation: u64, result: Result<api::GroupSync, ApiError> },
    Join { id: String, what: String, by_code: bool, result: Result<(), ApiError> },
    Leave { id: String, result: Result<(), ApiError> },
    DiscoverIds { uid: String, result: Result<Vec<String>, ApiError> },
    DiscoverGroups { uid: String, result: Result<Vec<GroupInfo>, ApiError> },
    ScoreUploaded { uid: String, increment: u64, result: Result<(), ApiError> },
    ChatMessages {
        uid: String,
        group_id: String,
        generation: u64,
        result: Result<api::GroupChatPage, ApiError>,
    },
    ChatSent {
        uid: String,
        group_id: String,
        generation: u64,
        content: String,
        reply_to: Option<ChatMessage>,
        result: Result<(), ApiError>,
    },
}

// ---------------------------------------------------------------------------
// Public actions used by the Groups view and the timer
// ---------------------------------------------------------------------------

impl FocusTodoApp {
    pub fn group_account(&self) -> Option<&FocusAccount> {
        self.data.focus.as_ref().filter(|a| a.is_valid())
    }

    pub fn group_logged_in(&self) -> bool {
        self.group_account().is_some()
    }

    /// Loads saved-account data once at startup (never blocks: runs on threads).
    pub fn group_startup(&mut self) {
        if let Some(acc) = self.group_account().cloned() {
            self.groups.name_input = default_name_input(Some(&acc));
            self.group_fetch_groups();
        }
    }

    pub fn group_start_login(&mut self) {
        if self.groups.login_pending {
            return;
        }
        let email = self.groups.email_input.trim().to_owned();
        let password = self.groups.password_input.clone();
        if email.is_empty() {
            self.groups.auth_notice = Some(Notice::error("Enter the email address of your Focus To-Do account."));
            return;
        }
        if password.is_empty() {
            self.groups.auth_notice = Some(Notice::error("Enter your Focus To-Do password."));
            return;
        }
        self.groups.login_pending = true;
        self.groups.auth_notice = None;
        self.groups.login_seq = self.groups.login_seq.wrapping_add(1);
        let seq = self.groups.login_seq;
        let tx = self.groups.tx.clone();
        thread::spawn(move || {
            let result = api::login(&email, &password);
            let _ = tx.send(GroupMsg::Login { seq, result });
        });
    }

    pub fn group_logout(&mut self) {
        if let Some(acc) = self.group_account().cloned() {
            let now = model::now_ms();
            self.groups.email_input = acc.email.clone();
            let _ = thread::spawn(move || {
                let _ = api::upload_focus_state(&acc, now);
            });
        }
        self.data.focus = None;
        self.data.selected_group = None;
        self.group_reset_runtime();
        self.dirty = true;
        self.save();
    }

    fn group_reset_runtime(&mut self) {
        let g = &mut self.groups;
        g.password_input.clear();
        g.name_input = TARGET_NAME.to_owned();
        g.join_input.clear();
        g.my_groups.clear();
        g.my_groups_loaded = false;
        g.groups_error = None;
        g.groups_pending = false;
        g.groups_refetch = false;
        g.selection_fresh = false;
        g.detail = None;
        g.discover_pool.clear();
        g.discover.clear();
        g.discover_loaded = false;
        g.discover_error = None;
        g.discover_pending = false;
        g.discover_for = None;
        g.join_pending = false;
        g.join_target = None;
        g.leave_pending = false;
        g.leave_error = None;
        g.login_pending = false;
        g.rename_pending = false;
        g.upload_pending = false;
        g.confirm_leave = false;
        g.auth_notice = None;
        g.account_notice = None;
        g.join_notice = None;
        g.page_notice = None;
        g.last_upload_attempt = None;
        g.chat.open(None);
        g.login_seq = g.login_seq.wrapping_add(1);
    }

    pub fn group_refresh(&mut self) {
        if !self.group_logged_in() {
            return;
        }
        self.group_fetch_groups_refresh();
        if let Some(sel) = self.data.selected_group.clone() {
            let already_loading = self.groups.detail.as_ref().is_some_and(|d| d.id == sel && d.loading);
            if !already_loading {
                self.group_fetch_detail(sel);
            }
        }
    }

    pub fn group_select(&mut self, id: &str) {
        if self.data.selected_group.as_deref() == Some(id) {
            return;
        }
        self.data.selected_group = Some(id.to_owned());
        self.groups.confirm_leave = false;
        self.groups.leave_error = None;
        self.groups.page_notice = None;
        self.groups.chat.open(None);
        self.dirty = true;
        self.group_fetch_detail(id.to_owned());
    }

    pub fn group_back(&mut self) {
        self.data.selected_group = None;
        self.groups.detail = None;
        self.groups.confirm_leave = false;
        self.groups.leave_error = None;
        self.groups.page_notice = None;
        self.groups.chat.open(None);
        self.dirty = true;
    }

    // ----- group discussion (chat) ------------------------------------------

    /// Starts (or retries) loading the discussion of the open group. `reset`
    /// forgets the sync cursor and re-reads the whole 14-day window.
    pub fn group_chat_fetch(&mut self, reset: bool) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        let Some(group_id) = self.groups.chat.group_id.clone() else {
            return;
        };
        if self.groups.chat.loading {
            return;
        }
        if reset {
            self.groups.chat.cursor = None;
        }
        let since = self
            .groups
            .chat
            .cursor
            .unwrap_or_else(|| model::now_ms() - CHAT_WINDOW_MS);
        self.groups.chat.loading = true;
        self.groups.chat.error = None;
        self.groups.chat.last_attempt = Some(Instant::now());
        let tx = self.groups.tx.clone();
        let generation = self.groups.chat.generation;
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::group_messages(&acc, &group_id, since);
            let _ = tx.send(GroupMsg::ChatMessages {
                uid,
                group_id,
                generation,
                result,
            });
        });
    }

    /// "Try again" / Refresh button in the discussion card.
    pub fn group_chat_retry(&mut self) {
        let reset = self.groups.chat.messages.is_empty() || self.groups.chat.cursor.is_none();
        if reset {
            self.groups.chat.error = None;
        }
        self.group_chat_fetch(reset);
    }

    /// Sends the draft as a new message (or as a reply to `reply_to`).
    pub fn group_chat_send(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        if self.groups.chat.sending || self.groups.chat.group_id.is_none() {
            return;
        }
        let Some(group_id) = self.groups.chat.group_id.clone() else {
            return;
        };
        let content: String = self
            .groups
            .chat
            .draft
            .trim()
            .chars()
            .take(CHAT_MAX_CHARS)
            .collect();
        if content.is_empty() {
            return;
        }
        let reply_to = self.groups.chat.reply_to.clone();
        // Clear the composer right away, like the official client; the text is
        // restored if Focus To-Do rejects the message.
        self.groups.chat.draft.clear();
        self.groups.chat.reply_to = None;
        self.groups.chat.sending = true;
        self.groups.chat.send_error = None;
        let tx = self.groups.tx.clone();
        let generation = self.groups.chat.generation;
        let uid = acc.uid.clone();
        let sent = content.clone();
        thread::spawn(move || {
            let result = api::send_group_message(&acc, &group_id, &sent, reply_to.as_ref());
            let _ = tx.send(GroupMsg::ChatSent {
                uid,
                group_id,
                generation,
                content: sent,
                reply_to,
                result,
            });
        });
    }

    /// Picks a message to answer (members can't reply to their own messages,
    /// like in Focus To-Do).
    pub fn group_chat_reply(&mut self, msg: &ChatMessage) {
        let mine = self.group_account().is_some_and(|a| a.uid == msg.user_id);
        if mine || self.groups.chat.sending {
            return;
        }
        self.groups.chat.send_error = None;
        self.groups.chat.reply_to = Some(msg.clone());
    }

    pub fn group_chat_cancel_reply(&mut self) {
        self.groups.chat.reply_to = None;
    }

    pub fn group_join_code(&mut self) {
        let code = self.groups.join_input.trim().to_ascii_uppercase();
        if code.is_empty() {
            self.groups.join_notice = Some(Notice::error("Enter a group code first."));
            return;
        }
        if code.len() > 16 || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
            self.groups.join_notice = Some(Notice::error("Group codes contain only letters and numbers, like SSZ5C."));
            return;
        }
        self.group_join(code.clone(), code, true);
    }

    pub fn group_join_recommended(&mut self, id: &str, name: &str) {
        self.group_join(id.to_owned(), name.to_owned(), false);
    }

    fn group_join(&mut self, id: String, what: String, by_code: bool) {
        let Some(acc) = self.group_account().cloned() else {
            self.groups.join_notice = Some(Notice::error("Sign in to your Focus To-Do account first."));
            return;
        };
        if self.groups.join_pending {
            return;
        }
        if self.groups.my_groups.iter().any(|g| g.id == id) {
            self.group_select(&id);
            return;
        }
        if self.groups.my_groups_loaded && self.groups.my_groups.len() >= MAX_GROUPS {
            let notice = Notice::error(format!(
                "Focus To-Do lets each account join up to {MAX_GROUPS} groups. Leave one before joining another."
            ));
            if by_code {
                self.groups.join_notice = Some(notice);
            } else {
                self.groups.page_notice = Some(notice);
            }
            return;
        }
        self.groups.join_pending = true;
        self.groups.join_target = Some(id.clone());
        self.groups.join_notice = None;
        self.groups.page_notice = None;
        let tx = self.groups.tx.clone();
        thread::spawn(move || {
            let result = api::join_group(&acc, &id);
            let _ = tx.send(GroupMsg::Join { id, what, by_code, result });
        });
    }

    pub fn group_leave(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        let Some(id) = self.data.selected_group.clone() else {
            return;
        };
        if self.groups.leave_pending {
            return;
        }
        self.groups.leave_pending = true;
        self.groups.leave_error = None;
        let tx = self.groups.tx.clone();
        thread::spawn(move || {
            let result = api::leave_group(&acc, &id);
            let _ = tx.send(GroupMsg::Leave { id, result });
        });
    }

    pub fn group_save_name(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        let name = self.groups.name_input.trim().to_owned();
        if name.is_empty() {
            self.groups.account_notice = Some(Notice::error("Display name can't be empty."));
            return;
        }
        if name.chars().count() > 50 {
            self.groups.account_notice = Some(Notice::error("Display name must be 50 characters or fewer."));
            return;
        }
        if name == acc.name {
            self.groups.account_notice = Some(Notice::info(format!("Your Focus To-Do name is already {name}.")));
            return;
        }
        if self.groups.rename_pending {
            return;
        }
        self.groups.rename_pending = true;
        self.groups.account_notice = None;
        let tx = self.groups.tx.clone();
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::update_username(&acc, &name);
            let _ = tx.send(GroupMsg::Rename { uid, result });
        });
    }

    /// "Show other groups": cycles through the recommended pool. When no pool is
    /// cached yet (or the last attempt failed) it (re)loads recommendations.
    pub fn group_show_more(&mut self) {
        if self.groups.discover_pending {
            return;
        }
        if self.groups.discover_pool.is_empty() {
            self.groups.discover_error = None;
            self.groups.discover_for = None;
            self.groups.discover_loaded = false;
            self.group_ensure_discover();
        } else {
            self.group_pick_discover();
        }
    }

    // ----- score + focus-state uploads -------------------------------------

    /// Called when a Focus session completes: queues its seconds and uploads.
    pub fn group_on_focus_completed(&mut self, seconds: u64) {
        if seconds == 0 {
            return;
        }
        let Some(acc) = self.data.focus.as_mut() else {
            return;
        };
        if !acc.is_valid() {
            return;
        }
        acc.pending_secs = acc.pending_secs.saturating_add(seconds);
        self.dirty = true;
        // Persist the pending counter before the upload can succeed and clear it.
        self.save();
        self.group_upload_pending();
    }

    pub fn group_upload_pending(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        if self.groups.upload_pending || acc.pending_secs == 0 {
            return;
        }
        let today = model::today();
        let today_secs = self.data.day_focus_seconds(today);
        let week_secs = self.data.week_focus_seconds(today);
        let increment = acc.pending_secs;
        self.groups.upload_pending = true;
        self.groups.last_upload_attempt = Some(Instant::now());
        let tx = self.groups.tx.clone();
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::upload_pomodoro_time(&acc, today_secs, week_secs, increment);
            let _ = tx.send(GroupMsg::ScoreUploaded { uid, increment, result });
        });
    }

    /// Publishes whether this app is currently in a running Focus session so
    /// group members see the "Focusing" state. Break/paused/idle states send
    /// "now" as the end time, exactly like the official extension.
    pub fn group_sync_focus_state(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        let now = model::now_ms();
        let end_ms = if self.timer.mode == Mode::Focus && self.timer.running {
            now + (self.timer.remaining.max(0.0) * 1000.0).round() as i64
        } else {
            now
        };
        thread::spawn(move || {
            let _ = api::upload_focus_state(&acc, end_ms);
        });
    }

    // ----- background request spawners --------------------------------------

    fn group_fetch_groups(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        if self.groups.groups_pending {
            return;
        }
        self.groups.groups_pending = true;
        self.groups.groups_error = None;
        let tx = self.groups.tx.clone();
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::my_groups(&acc);
            let _ = tx.send(GroupMsg::MyGroups { uid, result });
        });
    }

    fn group_fetch_groups_refresh(&mut self) {
        if self.group_account().is_none() {
            return;
        }
        if self.groups.groups_pending {
            self.groups.groups_refetch = true;
        } else {
            self.group_fetch_groups();
        }
    }

    fn group_fetch_detail(&mut self, id: String) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        self.groups.detail_gen = self.groups.detail_gen.wrapping_add(1);
        let generation = self.groups.detail_gen;
        match self.groups.detail.as_mut() {
            Some(d) if d.id == id => {
                d.req_gen = generation;
                d.loading = true;
                d.error = None;
            }
            _ => {
                let info = self.groups.my_groups.iter().find(|g| g.id == id).cloned();
                self.groups.detail = Some(GroupDetail {
                    id: id.clone(),
                    group: info,
                    users: Vec::new(),
                    fetched_at: Instant::now(),
                    loading: true,
                    error: None,
                    req_gen: generation,
                });
            }
        }
        self.groups.leave_error = None;
        let tx = self.groups.tx.clone();
        thread::spawn(move || {
            let result = api::group_sync(&acc, &id);
            let _ = tx.send(GroupMsg::Detail { id, generation, result });
        });
    }

    fn group_ensure_discover(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        let same_user = self.groups.discover_for.as_deref() == Some(acc.uid.as_str());
        if same_user && (self.groups.discover_pending || self.groups.discover_loaded || self.groups.discover_error.is_some()) {
            return;
        }
        self.groups.discover_for = Some(acc.uid.clone());
        self.groups.discover_pending = true;
        self.groups.discover_error = None;
        let tx = self.groups.tx.clone();
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::recommended_ids(&acc);
            let _ = tx.send(GroupMsg::DiscoverIds { uid, result });
        });
    }

    fn group_pick_discover(&mut self) {
        let Some(acc) = self.group_account().cloned() else {
            return;
        };
        if self.groups.discover_pending {
            return;
        }
        let joined: HashSet<&str> = self.groups.my_groups.iter().map(|g| g.id.as_str()).collect();
        let shown: HashSet<&str> = self.groups.discover.iter().map(|g| g.id.as_str()).collect();
        let mut ids: Vec<String> = Vec::new();
        for id in &self.groups.discover_pool {
            if !joined.contains(id.as_str()) && !shown.contains(id.as_str()) {
                ids.push(id.clone());
                if ids.len() == DISCOVER_BATCH {
                    break;
                }
            }
        }
        if ids.is_empty() {
            // Wrapped around: allow groups shown before, but never ones already joined.
            for id in &self.groups.discover_pool {
                if !joined.contains(id.as_str()) {
                    ids.push(id.clone());
                    if ids.len() == DISCOVER_BATCH {
                        break;
                    }
                }
            }
        }
        if ids.is_empty() {
            self.groups.discover.clear();
            self.groups.discover_loaded = true;
            return;
        }
        self.groups.discover_pending = true;
        self.groups.discover_error = None;
        let tx = self.groups.tx.clone();
        let uid = acc.uid.clone();
        thread::spawn(move || {
            let result = api::groups_by_ids(&acc, &ids);
            let _ = tx.send(GroupMsg::DiscoverGroups { uid, result });
        });
    }

    // ----- per-frame processing ---------------------------------------------

    /// Drains finished requests, retries queued score uploads and keeps the
    /// open leaderboard fresh. Requests repaints while work is in flight.
    pub fn group_logic(&mut self, ctx: &egui::Context) {
        let changed = self.handle_group_messages();

        if self.tab == Tab::Group && self.group_logged_in() {
            self.group_ensure_discover();
        }

        if let Some(acc) = self.group_account() {
            if acc.pending_secs > 0 && !self.groups.upload_pending {
                let wait = if self.tab == Tab::Group { 15 } else { 60 };
                let due = self.groups.last_upload_attempt.map_or(true, |t| t.elapsed() >= Duration::from_secs(wait));
                if due {
                    self.group_upload_pending();
                }
            }
        }

        if self.tab == Tab::Group {
            if let Some(sel) = self.data.selected_group.clone() {
                let interval = if self.timer.mode == Mode::Focus && self.timer.running { 30 } else { 60 };
                let have = self.groups.detail.as_ref().is_some_and(|d| d.id == sel);
                let due = match &self.groups.detail {
                    Some(d) if d.id == sel => !d.loading && d.fetched_at.elapsed() >= Duration::from_secs(interval),
                    // Selected from a previous launch: load it as soon as the page opens.
                    Some(_) | None => true,
                };
                if !have || due {
                    self.group_fetch_detail(sel.clone());
                }

                // Keep the open discussion synced: load the 14-day window when
                // the group opens, then poll incrementally.
                if self.group_logged_in() {
                    if self.groups.chat.group_id.as_deref() != Some(sel.as_str()) {
                        self.groups.chat.open(Some(&sel));
                        self.group_chat_fetch(true);
                    } else if !self.groups.chat.loading && !self.groups.chat.sending {
                        let wait = if self.groups.chat.error.is_some() { CHAT_RETRY } else { CHAT_POLL };
                        let due = self
                            .groups
                            .chat
                            .last_attempt
                            .map_or(true, |t| t.elapsed() >= wait);
                        if due {
                            self.group_chat_fetch(false);
                        }
                    }
                }
            }
        }

        let busy = self.group_busy();
        if changed {
            ctx.request_repaint();
        } else if busy {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }

    pub fn group_busy(&self) -> bool {
        let g = &self.groups;
        g.login_pending
            || g.rename_pending
            || g.groups_pending
            || g.join_pending
            || g.leave_pending
            || g.discover_pending
            || g.upload_pending
            || g.detail.as_ref().is_some_and(|d| d.loading)
            || g.chat.loading
            || g.chat.sending
    }

    fn handle_group_messages(&mut self) -> bool {
        let mut changed = false;
        while let Ok(msg) = self.groups.rx.try_recv() {
            changed = true;
            self.on_group_msg(msg);
        }
        changed
    }

    fn on_group_msg(&mut self, msg: GroupMsg) {
        match msg {
            GroupMsg::Login { seq, result } => self.on_login(seq, result),
            GroupMsg::Rename { uid, result } => self.on_rename(uid, result),
            GroupMsg::MyGroups { uid, result } => self.on_my_groups(uid, result),
            GroupMsg::Detail { id, generation, result } => self.on_detail(id, generation, result),
            GroupMsg::Join { id, what, by_code, result } => self.on_join(id, what, by_code, result),
            GroupMsg::Leave { id, result } => self.on_leave(id, result),
            GroupMsg::DiscoverIds { uid, result } => self.on_discover_ids(uid, result),
            GroupMsg::DiscoverGroups { uid, result } => self.on_discover_groups(uid, result),
            GroupMsg::ScoreUploaded { uid, increment, result } => self.on_score_uploaded(uid, increment, result),
            GroupMsg::ChatMessages { uid, group_id, generation, result } => {
                self.on_chat_messages(uid, group_id, generation, result)
            }
            GroupMsg::ChatSent { uid, group_id, generation, content, reply_to, result } => {
                self.on_chat_sent(uid, group_id, generation, content, reply_to, result)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Message handlers
// ---------------------------------------------------------------------------

impl FocusTodoApp {
    fn on_login(&mut self, seq: u64, result: Result<FocusAccount, ApiError>) {
        if seq != self.groups.login_seq {
            return;
        }
        self.groups.login_pending = false;
        match result {
            Ok(acc) => {
                {
                    let g = &mut self.groups;
                    g.password_input.clear();
                    g.name_input = default_name_input(Some(&acc));
                    g.auth_notice = None;
                    g.account_notice = Some(Notice::success("Connected to Focus To-Do."));
                    g.my_groups.clear();
                    g.my_groups_loaded = false;
                    g.groups_error = None;
                    g.groups_pending = false;
                    g.groups_refetch = false;
                    g.selection_fresh = false;
                    g.detail = None;
                    g.discover_pool.clear();
                    g.discover.clear();
                    g.discover_loaded = false;
                    g.discover_error = None;
                    g.discover_pending = false;
                    g.discover_for = None;
                    g.join_pending = false;
                    g.join_target = None;
                    g.join_notice = None;
                    g.leave_pending = false;
                    g.leave_error = None;
                    g.confirm_leave = false;
                    g.rename_pending = false;
                    g.upload_pending = false;
                    g.page_notice = None;
                    g.last_upload_attempt = None;
                    g.chat.open(None);
                }
                self.data.focus = Some(acc);
                self.data.selected_group = None;
                self.dirty = true;
                self.group_fetch_groups();
            }
            Err(err) => {
                self.groups.auth_notice = Some(Notice::error(err.message));
            }
        }
    }

    fn on_rename(&mut self, uid: String, result: Result<api::RenameOutcome, ApiError>) {
        match self.group_account() {
            Some(acc) if acc.uid == uid => {}
            _ => return,
        }
        self.groups.rename_pending = false;
        match result {
            Ok(outcome) => {
                if let Some(acc) = self.data.focus.as_mut() {
                    acc.name = outcome.name.clone();
                    acc.name_b64 = outcome.name_b64;
                }
                self.groups.name_input = outcome.name.clone();
                self.groups.account_notice = Some(Notice::success(format!(
                    "Display name saved as “{}”. Group leaderboards show it after they refresh.",
                    outcome.name
                )));
                self.dirty = true;
                if let Some(sel) = self.data.selected_group.clone() {
                    if self.groups.detail.as_ref().is_some_and(|d| d.id == sel) {
                        self.group_fetch_detail(sel);
                    }
                }
            }
            Err(err) => {
                self.groups.account_notice = Some(Notice::error(err.message));
            }
        }
    }

    fn on_my_groups(&mut self, uid: String, result: Result<Vec<GroupInfo>, ApiError>) {
        match self.group_account() {
            Some(acc) if acc.uid == uid => {}
            _ => return,
        }
        self.groups.groups_pending = false;
        match result {
            Ok(groups) => {
                self.groups.my_groups = groups;
                self.groups.my_groups_loaded = true;
                self.groups.groups_error = None;
                let joined: HashSet<String> = self.groups.my_groups.iter().map(|g| g.id.clone()).collect();
                self.groups.discover.retain(|g| !joined.contains(&g.id));

                // Keep the open group's info (name, member count, totals) in sync.
                if let Some(sel) = self.data.selected_group.clone() {
                    if let Some(info) = self.groups.my_groups.iter().find(|g| g.id == sel).cloned() {
                        self.groups.selection_fresh = false;
                        match self.groups.detail.as_mut() {
                            Some(d) if d.id == sel => d.group = Some(info),
                            _ => self.group_fetch_detail(sel),
                        }
                    } else if !self.groups.selection_fresh && !self.groups.groups_refetch {
                        // No longer a member (left on another device or reset remotely).
                        self.data.selected_group = None;
                        self.groups.detail = None;
                        self.groups.confirm_leave = false;
                        self.groups.leave_error = None;
                        self.groups.chat.open(None);
                        self.dirty = true;
                    }
                }

                // Refill recommendations when pruning removed the ones on screen.
                let refill = self.groups.discover_loaded
                    && self.groups.discover.is_empty()
                    && !self.groups.discover_pending
                    && self.groups.discover_error.is_none()
                    && !self.groups.discover_pool.is_empty();
                if refill {
                    self.group_pick_discover();
                }
            }
            Err(err) => {
                self.groups.my_groups_loaded = true;
                self.groups.groups_error = Some(err.message);
                if err.session_expired {
                    self.groups.account_notice = Some(Notice::error(
                        "Your Focus To-Do session has expired. Sign out and sign in again to see your groups.",
                    ));
                }
            }
        }
        if self.groups.groups_refetch && self.group_logged_in() {
            self.groups.groups_refetch = false;
            self.group_fetch_groups();
        }
    }

    fn on_detail(&mut self, id: String, generation: u64, result: Result<api::GroupSync, ApiError>) {
        let current = self
            .groups
            .detail
            .as_ref()
            .is_some_and(|d| d.id == id && d.req_gen == generation);
        if !current {
            return;
        }
        let mut group_update = None;
        if let Some(d) = self.groups.detail.as_mut() {
            d.loading = false;
            d.fetched_at = Instant::now();
            match result {
                Ok(sync) => {
                    let now = model::now_ms();
                    let mut users = sync.users;
                    users.sort_by(|a, b| {
                        let (at, aw) = member_today_week(a, now);
                        let (bt, bw) = member_today_week(b, now);
                        bw.cmp(&aw)
                            .then(bt.cmp(&at))
                            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    });
                    d.users = users;
                    d.error = None;
                    if let Some(g) = sync.group {
                        let merged = merge_group(d.group.take(), g);
                        d.group = Some(merged.clone());
                        group_update = Some(merged);
                    }
                }
                Err(err) => d.error = Some(err.message),
            }
        }
        if let Some(g) = group_update {
            if let Some(existing) = self.groups.my_groups.iter_mut().find(|m| m.id == g.id) {
                let merged = merge_group(Some(existing.clone()), g);
                *existing = merged;
            }
        }
    }

    fn on_join(&mut self, id: String, what: String, by_code: bool, result: Result<(), ApiError>) {
        self.groups.join_pending = false;
        self.groups.join_target = None;
        match result {
            Ok(()) => {
                if by_code {
                    self.groups.join_input.clear();
                }
                self.groups.join_notice = None;
                self.groups.page_notice = Some(Notice::success(format!("Joined {what}.")));
                self.groups.selection_fresh = true;
                self.data.selected_group = Some(id.clone());
                self.dirty = true;
                self.group_fetch_groups_refresh();
                self.group_fetch_detail(id);
            }
            Err(err) => {
                if by_code {
                    self.groups.join_notice = Some(Notice::error(err.message));
                } else {
                    self.groups.page_notice = Some(Notice::error(err.message));
                }
            }
        }
    }

    fn on_leave(&mut self, id: String, result: Result<(), ApiError>) {
        self.groups.leave_pending = false;
        match result {
            Ok(()) => {
                let name = self
                    .groups
                    .my_groups
                    .iter()
                    .find(|g| g.id == id)
                    .map(|g| g.name.clone())
                    .or_else(|| self.groups.detail.as_ref().and_then(|d| d.group.as_ref()).map(|g| g.name.clone()))
                    .unwrap_or_else(|| "the group".to_owned());
                self.groups.my_groups.retain(|g| g.id != id);
                if self.data.selected_group.as_deref() == Some(id.as_str()) {
                    self.data.selected_group = None;
                    self.dirty = true;
                }
                self.groups.detail = None;
                self.groups.confirm_leave = false;
                self.groups.leave_error = None;
                self.groups.chat.open(None);
                self.groups.page_notice = Some(Notice::success(format!("You left {name}.")));
                self.group_fetch_groups_refresh();
            }
            Err(err) => {
                self.groups.leave_error = Some(err.message);
            }
        }
    }

    fn on_discover_ids(&mut self, uid: String, result: Result<Vec<String>, ApiError>) {
        if self.group_account().map(|a| a.uid.as_str()) != Some(uid.as_str()) {
            return;
        }
        self.groups.discover_pending = false;
        match result {
            Ok(ids) => {
                self.groups.discover_pool = ids;
                self.groups.discover_loaded = true;
                self.groups.discover_error = None;
                self.group_pick_discover();
            }
            Err(err) => {
                self.groups.discover_loaded = true;
                self.groups.discover_error = Some(err.message);
            }
        }
    }

    fn on_discover_groups(&mut self, uid: String, result: Result<Vec<GroupInfo>, ApiError>) {
        if self.group_account().map(|a| a.uid.as_str()) != Some(uid.as_str()) {
            return;
        }
        self.groups.discover_pending = false;
        match result {
            Ok(groups) => {
                let joined: HashSet<String> = self.groups.my_groups.iter().map(|g| g.id.clone()).collect();
                self.groups.discover = groups.into_iter().filter(|g| !joined.contains(&g.id)).collect();
                self.groups.discover_loaded = true;
                self.groups.discover_error = None;
            }
            Err(err) => {
                self.groups.discover_error = Some(err.message);
            }
        }
    }

    fn on_chat_messages(
        &mut self,
        uid: String,
        group_id: String,
        generation: u64,
        result: Result<api::GroupChatPage, ApiError>,
    ) {
        let account_ok = self.group_account().map(|a| a.uid.as_str()) == Some(uid.as_str());
        let current = self.groups.chat.group_id.as_deref() == Some(group_id.as_str())
            && self.groups.chat.generation == generation;
        if !account_ok || !current {
            return;
        }
        let chat = &mut self.groups.chat;
        chat.loading = false;
        chat.last_attempt = Some(Instant::now());
        match result {
            Ok(page) => {
                merge_chat_messages(&mut chat.messages, page.messages);
                if page.timestamp > 0 {
                    // Never move the cursor backwards, otherwise the same
                    // messages would be fetched again on every poll.
                    chat.cursor = Some(match chat.cursor {
                        Some(old) => old.max(page.timestamp),
                        None => page.timestamp,
                    });
                }
                chat.loaded = true;
                chat.error = None;
                chat.last_ok = Some(Instant::now());
            }
            Err(err) => {
                chat.error = Some(if err.session_expired {
                    "Your Focus To-Do session has expired. Sign out and sign in again to read and send messages.".to_owned()
                } else {
                    err.message
                });
            }
        }
    }

    fn on_chat_sent(
        &mut self,
        uid: String,
        group_id: String,
        generation: u64,
        content: String,
        reply_to: Option<ChatMessage>,
        result: Result<(), ApiError>,
    ) {
        let account_ok = self.group_account().map(|a| a.uid.as_str()) == Some(uid.as_str());
        let current = self.groups.chat.group_id.as_deref() == Some(group_id.as_str())
            && self.groups.chat.generation == generation;
        if !account_ok || !current {
            return;
        }
        let chat = &mut self.groups.chat;
        chat.sending = false;
        match result {
            Ok(()) => {
                chat.send_error = None;
                // Pull the stored message (with its server id and timestamp) right away.
                chat.last_attempt = None;
            }
            Err(err) => {
                // Give the text back so nothing typed is lost; the user can retry.
                if chat.draft.trim().is_empty() {
                    chat.draft = content;
                }
                if chat.reply_to.is_none() {
                    chat.reply_to = reply_to;
                }
                chat.send_error = Some(if err.session_expired {
                    "Your Focus To-Do session has expired. Sign out and sign in again to send messages.".to_owned()
                } else {
                    err.message
                });
            }
        }
    }

    fn on_score_uploaded(&mut self, uid: String, increment: u64, result: Result<(), ApiError>) {
        let Some(acc) = self.data.focus.as_mut() else {
            return;
        };
        if acc.uid != uid {
            return;
        }
        self.groups.upload_pending = false;
        match result {
            Ok(()) => {
                acc.pending_secs = acc.pending_secs.saturating_sub(increment);
                self.dirty = true;
                if self.tab == Tab::Group {
                    self.groups.account_notice = Some(Notice::success("Focus score synced to Focus To-Do."));
                }
            }
            Err(err) => {
                if self.tab == Tab::Group {
                    let text = if err.session_expired {
                        "Your Focus To-Do session has expired. Sign out and sign in again to resume score sync."
                    } else {
                        "Score sync failed. Your focus time is saved and will retry automatically."
                    };
                    self.groups.account_notice = Some(Notice::error(text));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Leaderboard helpers (mirror the official client's handling of stored scores)
// ---------------------------------------------------------------------------

/// Effective `(today, week)` focus seconds for a group member.
///
/// The server stores whatever totals a member's client last uploaded, so a
/// member who hasn't focused today can still carry yesterday's numbers. Like
/// the official extension, only count today's total when the member updated
/// today, only count the weekly total inside the current Monday-based week and
/// treat Monday's total as the whole week (the server's weekly bucket resets
/// lazily). When the update timestamp is missing, trust the raw values.
pub fn member_today_week(u: &GroupUser, now_ms: i64) -> (u64, u64) {
    let Some(updated) = u.updated_ms.filter(|&ms| ms > 0) else {
        return (u.today_secs, u.week_secs);
    };
    let (Some(now_dt), Some(upd_dt)) = (
        Local.timestamp_millis_opt(now_ms).single(),
        Local.timestamp_millis_opt(updated).single(),
    ) else {
        return (u.today_secs, u.week_secs);
    };
    let today_date = now_dt.date_naive();
    let upd_date = upd_dt.date_naive();
    let today = if upd_date == today_date { u.today_secs } else { 0 };
    let monday = today_date - chrono::Duration::days(today_date.weekday().num_days_from_monday() as i64);
    let in_week = upd_date >= monday && upd_date <= today_date;
    let week = if !in_week {
        0
    } else if upd_date == today_date && today_date.weekday() == Weekday::Mon {
        today
    } else {
        u.week_secs
    };
    (today, week)
}

// ---------------------------------------------------------------------------
// Discussion (chat) helpers
// ---------------------------------------------------------------------------

/// A top-level message together with the answers posted under it.
pub struct ChatThread {
    pub root: ChatMessage,
    pub replies: Vec<ChatMessage>,
}

/// The thread list ready to display, oldest first (latest thread at the
/// bottom, right above the composer).
pub struct ChatThreads {
    pub threads: Vec<ChatThread>,
    /// Top-level threads inside the 14-day window, before the display cap.
    pub total_threads: usize,
    /// Messages shown (thread roots + their replies).
    pub shown_messages: usize,
}

/// Organises raw server messages into threads like the official client: only
/// top-level messages from the last 14 days start a thread (newest `limit`
/// kept), replies are attached to their root by `parentId` and sorted oldest
/// first. Replies whose root fell out of the window are not shown.
pub fn chat_threads(messages: &[ChatMessage], now_ms: i64, limit: usize) -> ChatThreads {
    let cutoff = now_ms - CHAT_WINDOW_MS;
    let mut roots: Vec<&ChatMessage> = messages
        .iter()
        .filter(|m| !m.is_reply())
        .filter(|m| m.creation_date == 0 || m.creation_date as i64 >= cutoff)
        .collect();
    roots.sort_by(|a, b| {
        a.creation_date
            .cmp(&b.creation_date)
            .then_with(|| a.id.cmp(&b.id))
    });
    let total_threads = roots.len();
    if roots.len() > limit {
        roots.drain(..roots.len() - limit);
    }
    let mut threads: Vec<ChatThread> = Vec::with_capacity(roots.len());
    let mut shown_messages = 0usize;
    for root in roots {
        let mut replies: Vec<ChatMessage> = messages
            .iter()
            .filter(|m| m.is_reply() && m.parent_id == root.id && m.id != root.id)
            .cloned()
            .collect();
        replies.sort_by(|a, b| {
            a.creation_date
                .cmp(&b.creation_date)
                .then_with(|| a.id.cmp(&b.id))
        });
        shown_messages += 1 + replies.len();
        threads.push(ChatThread {
            root: root.clone(),
            replies,
        });
    }
    ChatThreads {
        threads,
        total_threads,
        shown_messages,
    }
}

/// Merges freshly fetched messages into the local list by message id (the
/// server sends updates as well as new messages). Returns `true` when
/// anything was added or changed.
pub fn merge_chat_messages(local: &mut Vec<ChatMessage>, incoming: Vec<ChatMessage>) -> bool {
    let mut changed = false;
    for msg in incoming {
        if msg.id.trim().is_empty() {
            continue;
        }
        match local.iter_mut().find(|m| m.id == msg.id) {
            Some(existing) => {
                if existing.content != msg.content
                    || existing.parent_id != msg.parent_id
                    || existing.reply_message_id != msg.reply_message_id
                    || existing.reply_username != msg.reply_username
                    || existing.username != msg.username
                    || existing.creation_date != msg.creation_date
                {
                    *existing = msg;
                    changed = true;
                }
            }
            None => {
                local.push(msg);
                changed = true;
            }
        }
    }
    changed
}

fn short_date(ms: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let Some(dt) = Local.timestamp_millis_opt(ms as i64).single() else {
        return String::new();
    };
    let month = MONTHS[(dt.month0() as usize).min(11)];
    let now_year = Local::now().year();
    if dt.year() == now_year {
        format!("{month} {}", dt.day())
    } else {
        format!("{month} {} {}", dt.day(), dt.year())
    }
}

/// Compact "time ago" label used on chat bubbles.
pub fn chat_time_label(ms: u64, now_ms: i64) -> String {
    if ms == 0 {
        return String::new();
    }
    let diff_ms = now_ms - ms as i64;
    if diff_ms < 60_000 {
        return "just now".to_owned();
    }
    let secs = diff_ms / 1000;
    if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else if secs < 7 * 86_400 {
        format!("{}d ago", secs / 86_400)
    } else {
        short_date(ms)
    }
}

/// Fills gaps in freshly synced group info from what we already knew, so a
/// sparse `/v61/group/sync` payload never blanks out the member count or name.
fn merge_group(old: Option<GroupInfo>, new: GroupInfo) -> GroupInfo {
    let Some(old) = old else { return new };
    GroupInfo {
        id: if new.id.is_empty() { old.id } else { new.id },
        name: if new.name.trim().is_empty() { old.name } else { new.name },
        profile: if new.profile.trim().is_empty() { old.profile } else { new.profile },
        member_num: if new.member_num > 0 { new.member_num } else { old.member_num },
        total_pomodoro_time: if new.total_pomodoro_time > 0 {
            new.total_pomodoro_time
        } else {
            old.total_pomodoro_time
        },
        leader_id: if new.leader_id.is_empty() { old.leader_id } else { new.leader_id },
        creation_date: if new.creation_date > 0 { new.creation_date } else { old.creation_date },
        hidden: new.hidden || old.hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, parent: &str, date_ms: i64) -> ChatMessage {
        ChatMessage {
            id: id.to_owned(),
            group_id: "3VWOR".to_owned(),
            user_id: format!("u-{id}"),
            username: "VGVzdA==".to_owned(),
            content: format!("content {id}"),
            parent_id: parent.to_owned(),
            creation_date: date_ms.max(0) as u64,
            ..Default::default()
        }
    }

    #[test]
    fn chat_threads_group_replies_and_keep_the_newest_threads() {
        let now = 1_800_000_000_000_i64;
        let day = 86_400_000_i64;
        let hour = 3_600_000_i64;
        let messages = vec![
            // Older than the 14-day window: must not start a thread.
            msg("old", "", now - 20 * day),
            // Root with two replies, listed out of order.
            msg("r1", "", now - 3 * day),
            msg("a2", "r1", now - 3 * day + 30_000),
            msg("a1", "r1", now - 3 * day + 10_000),
            msg("r2", "", now - 2 * day),
            msg("r3", "", now - hour),
            msg("b1", "r3", now - hour + 5_000),
            // Reply whose root is no longer in the window: dropped.
            msg("orphan", "gone", now - hour),
            // Reply pointing at an old root: dropped with it.
            msg("a-old", "old", now - 19 * day),
        ];

        let all = chat_threads(&messages, now, 10);
        assert_eq!(all.total_threads, 3);
        assert_eq!(all.threads.len(), 3);
        // Oldest thread first (it sits at the top of the chat).
        let ids: Vec<&str> = all.threads.iter().map(|t| t.root.id.as_str()).collect();
        assert_eq!(ids, ["r1", "r2", "r3"]);
        // Replies are attached to their root, oldest first.
        let replies: Vec<&str> = all.threads[0].replies.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(replies, ["a1", "a2"]);
        assert!(all.threads[1].replies.is_empty());
        assert_eq!(all.threads[2].replies.len(), 1);
        // r1 + 2 replies, r2, r3 + 1 reply
        assert_eq!(all.shown_messages, 6);

        // Cap: only the two newest threads stay, with their replies.
        let capped = chat_threads(&messages, now, 2);
        assert_eq!(capped.total_threads, 3);
        let ids: Vec<&str> = capped.threads.iter().map(|t| t.root.id.as_str()).collect();
        assert_eq!(ids, ["r2", "r3"]);
        assert_eq!(capped.threads[1].replies[0].id, "b1");
        assert_eq!(capped.shown_messages, 3);

        // A reply whose root is missing never shows up as a thread of its own.
        assert!(all.threads.iter().all(|t| t.root.id != "orphan" && t.root.id != "old"));
    }

    #[test]
    fn chat_threads_boundary_and_ties_are_stable() {
        let now = 1_800_000_000_000_i64;
        let at_cutoff = now - CHAT_WINDOW_MS;
        let just_too_old = at_cutoff - 1;
        let messages = vec![
            msg("too-old", "", just_too_old),
            msg("edge", "", at_cutoff),
            msg("tie-b", "", at_cutoff + 1_000),
            msg("tie-a", "", at_cutoff + 1_000),
            // Missing timestamp (0) is kept rather than silently vanishing.
            msg("undated", "", 0),
        ];
        let threads = chat_threads(&messages, now, 50);
        let ids: Vec<&str> = threads.threads.iter().map(|t| t.root.id.as_str()).collect();
        // Missing dates sort first, then creation date, ties by id.
        assert_eq!(ids, ["undated", "edge", "tie-a", "tie-b"]);
        assert_eq!(threads.total_threads, 4);
        assert!(chat_threads(&messages, now, 0).threads.is_empty());
    }

    #[test]
    fn merge_chat_messages_adds_updates_and_ignores_duplicates() {
        let mut local = vec![msg("r1", "", 1_000)];
        let mut edited = msg("r1", "", 1_000);
        edited.content = "edited".to_owned();
        let changed = merge_chat_messages(
            &mut local,
            vec![
                edited,
                msg("r2", "", 2_000),
                msg("r2", "", 2_000),
                msg("", "", 3_000),
            ],
        );
        assert!(changed);
        assert_eq!(local.len(), 2);
        assert_eq!(local[0].content, "edited");
        assert_eq!(local[1].id, "r2");

        // Same payload again: nothing changes.
        let snapshot = local.clone();
        let again = merge_chat_messages(&mut local, snapshot);
        assert!(!again);
        assert_eq!(local.len(), 2);
    }

    #[test]
    fn chat_time_label_is_compact_and_handles_future_clock_skew() {
        let now = 1_800_000_000_000_i64;
        assert_eq!(chat_time_label(0, now), "");
        assert_eq!(chat_time_label((now - 10_000) as u64, now), "just now");
        assert_eq!(chat_time_label((now + 30_000) as u64, now), "just now");
        assert_eq!(chat_time_label((now - 5 * 60_000) as u64, now), "5m ago");
        assert_eq!(chat_time_label((now - 3 * 3_600_000) as u64, now), "3h ago");
        assert_eq!(chat_time_label((now - 2 * 86_400_000) as u64, now), "2d ago");
        let older = chat_time_label((now - 40 * 86_400_000) as u64, now);
        assert!(!older.is_empty() && !older.ends_with("ago"), "older label: {older}");
    }
}
