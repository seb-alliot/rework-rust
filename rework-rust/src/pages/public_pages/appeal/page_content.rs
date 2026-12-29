//! What the page shows of the appeals of a server: one state at a time, told apart in the
//! order of the Svelte page.
use runique::chrono_tz::Tz;
use runique::prelude::{serde_json::Value, *};

use super::{
    Visitor,
    answers::{Appeals, Eligibility, Sanction, SavedForm, Viewer},
    shown_parts::{Head, Message, ShownForm, ShownSanction, messages_of},
};
use tools::writing::{
    local_dates::{DatedText, LocalDate, Written},
    translated_texts::{text, text_with},
};

/// Where the server writes the dates, until the browser does.
pub(super) const ZONE: Tz = Tz::Europe__Paris;

/// The order the bot reads the kinds in: the form of the first one picked wins.
const KINDS: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];

/// The refusals that have words of their own; the others say an appeal is open.
const REFUSALS: [&str; 4] = ["not_banned", "blacklisted", "cooldown", "nothing_to_appeal"];

/// What was just done here, which the bot's answer doesn't say.
#[derive(Clone, Copy, PartialEq)]
pub enum Done {
    Nothing,
    Sent,
    Answered,
}

#[derive(Serialize)]
pub struct Content {
    server: String,
    state: &'static str,
    /// The forms the page may show, the usual one without a `kind`.
    forms: Vec<ShownForm>,
    /// Of the form shown first.
    head: Head,
    /// Of the form whose answers were just sent.
    confirmation: String,
    who: String,
    /// Under the name of who is signed in: why they may ask.
    found: String,
    account: String,
    sanctions: Vec<ShownSanction>,
    most: usize,
    pick_hint: String,
    limit: String,
    /// Without a ban, an appeal that names no sanction is about nothing.
    must_pick: bool,
    messages: Vec<Message>,
    is_forwarded: bool,
    pending: Option<DatedText>,
    accepted: Option<DatedText>,
    reason: String,
    denied: String,
    until: Option<LocalDate>,
}

impl Content {
    /// `picked`: the sanctions picked when it opens, or that were just contested.
    pub fn of(appeals: Appeals, visitor: Option<&Visitor>, picked: &[String], done: Done) -> Self {
        let icon = appeals.guild_icon.as_ref();
        let welcome = appeals.welcome_text.as_ref();
        let drawn = |kind: &str, form: &SavedForm| ShownForm::of(kind, form, icon, welcome);
        let nothing = SavedForm {
            structure: Value::Null,
            theme: Value::Null,
            custom_css: None,
        };
        // The usual one first: without it, the page has a head all the same.
        let mut forms = vec![drawn("", appeals.form.as_ref().unwrap_or(&nothing))];
        for kind in KINDS {
            if let Some(Some(form)) = appeals.forms_by_type.get(kind) {
                forms.push(drawn(kind, form));
            }
        }

        let viewer = appeals.viewer.as_ref();
        let latest = viewer.and_then(|viewer| viewer.latest_appeal.as_ref());
        let rights = viewer.map(|viewer| &viewer.eligibility);
        let allowed = rights.filter(|rights| rights.eligible);
        let name = viewer
            .and_then(|viewer| viewer.username.clone())
            .filter(|name| !name.is_empty());
        let most = allowed
            .and_then(|rights| rights.max_selectable)
            .unwrap_or(3);
        let is_picked = |sanction: &Sanction| picked.contains(&sanction.id);
        let sanctions = allowed.map_or(&[] as &[Sanction], |rights| rights.sanctions.as_slice());
        let kinds: Vec<&str> = sanctions
            .iter()
            .filter(|sanction| is_picked(sanction))
            .map(|sanction| sanction.kind.as_str())
            .collect();
        let first = forms
            .iter()
            .position(|form| kinds.contains(&form.kind.as_str()));
        let has_form = appeals.form.is_some() || first.is_some();
        let state = state_of(visitor, viewer, done, has_form);
        let shown = &mut forms[first.unwrap_or(0)];
        shown.is_first = true;
        let limited = |key: &str| text_with(key, &[("count", &most.to_string())]);
        let account = name
            .clone()
            .or_else(|| viewer.map(|viewer| viewer.user_id.clone()));
        let who = name.or_else(|| visitor.map(|visitor| visitor.username.clone()));
        Self {
            server: appeals.guild_name.clone().unwrap_or_default(),
            state,
            confirmation: shown.confirmation.clone(),
            head: shown.head.clone(),
            who: text_with("pa_logged_in_as", &[("name", &who.unwrap_or_default())]),
            found: allowed.map_or_else(String::new, found_text),
            account: account.unwrap_or_default(),
            must_pick: allowed.is_some_and(|rights| !rights.banned),
            most,
            pick_hint: limited("pa_pick_sanctions_desc"),
            limit: limited("pa_max_sanctions"),
            messages: latest
                .map_or_else(Vec::new, |latest| messages_of(latest, state == "pending")),
            is_forwarded: done == Done::Answered,
            pending: latest.map(|latest| dated("pa_pending_desc_dated", &latest.created_at)),
            accepted: latest.filter(|latest| latest.status == "ACCEPTED").map(
                |latest| match &latest.decided_at {
                    Some(date) => dated("pa_accepted_on", date),
                    None => DatedText::of("pa_accepted_on", LocalDate::said(String::new())),
                },
            ),
            reason: latest
                .and_then(|latest| latest.decision_reason.as_ref())
                .map_or_else(String::new, |why| {
                    text_with("pa_reason", &[("reason", why)])
                }),
            denied: latest
                .and_then(|latest| latest.decision_reason.as_ref())
                .map_or_else(
                    || text("pa_denied_recently_desc"),
                    |why| text_with("pa_denied_recently_desc_reason", &[("reason", why)]),
                ),
            until: rights
                .and_then(|rights| rights.cooldown_ends_at.as_ref())
                .map(|date| LocalDate::of(date, Written::LongDay, &ZONE)),
            sanctions: sanctions
                .iter()
                .map(|sanction| ShownSanction::of(sanction, is_picked(sanction)))
                .collect(),
            forms,
        }
    }

    /// The title of the page.
    pub fn title(&self) -> String {
        let server = if self.server.is_empty() {
            "Kotbo"
        } else {
            &self.server
        };
        text_with("pa_head_title", &[("server", server)])
    }
}

fn state_of(
    visitor: Option<&Visitor>,
    viewer: Option<&Viewer>,
    done: Done,
    has_form: bool,
) -> &'static str {
    let status = viewer
        .and_then(|viewer| viewer.latest_appeal.as_ref())
        .map(|latest| latest.status.as_str());
    let refusal = viewer
        .filter(|viewer| !viewer.eligibility.eligible)
        .map(|viewer| viewer.eligibility.blocked_by.as_deref().unwrap_or_default());
    match (done, status, refusal) {
        _ if visitor.is_none() => "sign-in",
        (Done::Sent, ..) => "sent",
        (Done::Answered, ..) | (_, Some("PENDING"), _) => "pending",
        (_, Some("NEEDS_INFO"), _) => "asked",
        (.., Some(why)) => REFUSALS
            .into_iter()
            .find(|known| *known == why)
            .unwrap_or("active_appeal"),
        _ if has_form && viewer.is_some() => "form",
        _ => "no-form",
    }
}

fn found_text(rights: &Eligibility) -> String {
    let reason = rights.ban_reason.as_ref().filter(|why| !why.is_empty());
    match reason {
        Some(why) => text_with("pa_ban_confirmed_reason", &[("reason", why)]),
        None if rights.banned => text("pa_ban_confirmed"),
        None => text_with(
            "pa_sanctions_found",
            &[("count", &rights.sanctions.len().to_string())],
        ),
    }
}

fn dated(name: &str, date: &DateTime<Utc>) -> DatedText {
    DatedText::of(name, LocalDate::of(date, Written::LongDay, &ZONE))
}
