//! `POST /dashboard/{guild_id}/tickets/config/save`: how the support of the server is
//! set up (`guild::tickets::change_settings`, which keeps the limits). It puts back the
//! usual value of what it isn't sent: the page sends everything, shown or not.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use crate::formulaires::shared::page_form::{
    List, PageForm,
    Sent::{Json, Number, Several, Toggle, Words, WordsOrNull},
    line_start, page_form,
};

/// The profiles the staff answers under.
pub const PROFILES: &str = "ticketReplyProfiles";
pub const MOST_PROFILES: usize = 10;
/// The kinds of tickets: as many as the server wants. Each is a `TicketKind`.
pub const KINDS: &str = "ticketTypes";
/// The questions of a kind.
pub const QUESTIONS: &str = "formCustomFields";
pub const MOST_QUESTIONS: usize = 5;

page_form!(
    /// The settings, without the kinds of tickets.
    TicketConfig,
    "ticket_config",
    &[
        ("ticketMode", Words),
        ("ticketCategoryId", WordsOrNull),
        ("ticketChannelId", WordsOrNull),
        ("ticketLogChannelId", WordsOrNull),
        ("ticketDmRelayChannelId", WordsOrNull),
        ("ticketStaffRoleId", WordsOrNull),
        ("ticketStaffRoleIds", Several),
        ("ticketSupervisorRoleIds", Several),
        ("ticketPingRoleIds", Several),
        ("ticketAllowOverclaim", Toggle),
        ("ticketOverclaimPermission", Words),
        ("ticketAutoClaimOnReply", Toggle),
        ("ticketLockUntilClaim", Toggle),
        ("ticketApprovalEnabled", Toggle),
        ("ticketApprovalChannelId", WordsOrNull),
        ("ticketQuotaOpenEnabled", Toggle),
        ("ticketQuotaOpenMax", Number),
        ("ticketQuotaCooldownEnabled", Toggle),
        ("ticketQuotaCooldownMinutes", Number),
        ("ticketQuotaPeriodEnabled", Toggle),
        ("ticketQuotaPeriodMax", Number),
        ("ticketQuotaPeriodHours", Number),
        ("ticketQuotaReopenEnabled", Toggle),
        ("ticketQuotaReopenMax", Number),
        ("ticketQuotaStaffLoadMode", Words),
        ("ticketQuotaStaffLoadMax", Number),
        ("ticketQuotaStaffLoadBypassRoleIds", Several),
        ("ticketSlaFirstResponseMinutes", Number),
        ("ticketSlaResolutionHours", Number),
        ("ticketInactivityEnabled", Toggle),
        ("ticketInactivityHours", Number),
        ("ticketInactivityMessage", Words),
        ("ticketStaffReminderEnabled", Toggle),
        ("ticketStaffReminderMinutes", Number),
        ("ticketStaffReminderTarget", Words),
        ("ticketStaffReminderChannelId", Words),
        ("ticketEmbedTitle", Words),
        ("ticketEmbedButtonText", Words),
        ("ticketEmbedDesc", Words),
        ("ticketEmbedThumbnail", Words),
        ("ticketEmbedImage", Words),
        ("ticketEmbedAuthorName", Words),
        ("ticketEmbedAuthorIcon", Words),
        ("ticketEmbedColor", Words),
        ("ticketEmbedFooter", Words),
        ("ticketEmbedType", Words),
        ("ticketWelcomeTitle", Words),
        ("ticketWelcomeDesc", Words),
        ("ticketWelcomeThumbnail", Words),
        ("ticketWelcomeImage", Words),
        ("ticketWelcomeColor", Words),
        ("ticketWelcomeFooter", Words),
        ("ticketRecordingNoticeEnabled", Toggle),
        ("ticketRecordingNoticeSeconds", Number),
        ("ticketRecordingNoticeText", WordsOrNull),
        ("ticketSatisfactionCommentEnabled", Toggle),
        ("ticketSatisfactionCommentQuestion", Words),
        ("ticketSatisfactionCommentTimeout", Number),
        ("ticketSatisfactionLogChannelId", WordsOrNull),
        ("ticketSatisfactionLogAnonymous", Toggle),
        ("ticketArchiveCategoryId", WordsOrNull),
        ("ticketArchiveKeepOpenerView", Toggle),
        ("ticketHistoryPanelEnabled", Toggle),
        ("ticketSelfReopenEnabled", Toggle),
        ("ticketSelfDeleteEnabled", Toggle),
        ("ticketWebFormEnabled", Toggle),
        ("ticketWebSlug", Words),
        ("ticketInboundEmailEnabled", Toggle),
        ("ticketInboundEmailAddress", WordsOrNull),
        ("ticketInboundEmailSecret", WordsOrNull),
    ],
    &[List {
        name: PROFILES,
        most: MOST_PROFILES,
        fields: &[("id", Words), ("name", Words), ("avatarUrl", WordsOrNull)],
        lists: &[],
    }],
);

impl TicketConfig {
    /// The kinds, in the order of the page.
    pub fn completes(&self, body: &mut Map<String, Value>, sent: &StrMap) {
        let kinds: Vec<Value> = places_in(sent, KINDS)
            .into_iter()
            .map(|at| Value::Object(TicketKind::sent_at(sent, at)))
            .collect();
        body.insert(KINDS.into(), json!(kinds));
    }
}

page_form!(
    /// A kind of ticket, a line of the settings. The line `at` has the fields
    /// `ticketTypes_{at}_{field}`, as those of `page_form::List`: a list has a most,
    /// which the kinds don't.
    TicketKind,
    "ticket_kind",
    &[
        ("id", Words),
        ("label", Words),
        ("emoji", Words),
        ("buttonStyle", Words),
        ("description", Words),
        ("mode", Words),
        ("anonymous", Toggle),
        ("staffServerRelay", Toggle),
        ("staffServerChannel", Toggle),
        ("staffServerCategoryId", Words),
        ("categoryId", Words),
        ("staffRoleIds", Several),
        ("supervisorRoleIds", Several),
        ("pingRoleIds", Several),
        ("openerRoleIds", Several),
        ("welcomeTitle", Words),
        ("welcomeDesc", Words),
        ("embedColor", Words),
        ("embedThumbnail", Words),
        ("embedImage", Words),
        ("embedFooter", Words),
        ("panelChannelId", Words),
        ("panelTitle", Words),
        ("panelDesc", Words),
        ("formEnabled", Toggle),
        ("lockUntilClaim", Json),
        ("requireApproval", Json),
        ("quotaOpenMax", Number),
        ("quotaCooldownMinutes", Number),
        ("quotaPeriodMax", Number),
        ("quotaReopenMax", Number),
    ],
    &[List {
        name: QUESTIONS,
        most: MOST_QUESTIONS,
        fields: &[
            ("id", Words),
            ("label", Words),
            ("placeholder", Words),
            ("style", Words),
            ("required", Toggle),
            ("choices", Words),
        ],
        lists: &[],
    }],
);

impl TicketKind {
    /// The kind of the line `at`, as the route reads it.
    pub fn sent_at(sent: &StrMap, at: usize) -> Map<String, Value> {
        let start = line_start("", KINDS, at);
        let line: StrMap = sent
            .iter()
            .filter_map(|(name, value)| {
                Some((name.strip_prefix(&start)?.to_owned(), value.clone()))
            })
            .collect();
        let mut form = Forms::new("");
        Self::register_fields(&mut form);
        form.fill(&line, Method::POST);
        let mut kind = Self::from_form(form).body(&line);
        // The first role copied: the screens that read only one stay right.
        let first = kind["staffRoleIds"][0].as_str().unwrap_or_default();
        let first = json!(first);
        kind.insert("staffRoleId".into(), first);
        let questions = kind.get_mut(QUESTIONS).and_then(Value::as_array_mut);
        for question in questions.into_iter().flatten() {
            let is_choice = matches!(question["style"].as_str(), Some("SELECT" | "RADIO"));
            let written = question["choices"].as_str().filter(|_| is_choice);
            let choices = written.unwrap_or_default().split(',').map(str::trim);
            let choices: Vec<_> = choices.filter(|choice| !choice.is_empty()).collect();
            question["choices"] = json!(choices);
        }
        kind
    }
}

/// The lines of the list `name` that the form sent, in the order of the page.
pub fn places_in(sent: &StrMap, name: &str) -> Vec<usize> {
    let places = sent.get(name).map(String::as_str).unwrap_or_default();
    let places = places.split(',');
    places.filter_map(|at| at.trim().parse().ok()).collect()
}
