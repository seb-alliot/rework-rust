//! The lists of the settings of the tickets, saved with `TicketSettings`: the kinds of
//! tickets, their questions, and the profiles the staff answers under. Each holds lines
//! added and removed one by one, kept in JSON: `guild::tickets::ticket_types` brings what
//! they hold back within the limits of Discord.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::page_form::{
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
    /// A profile, a line of the settings: `ticketReplyProfiles_{at}_{field}`.
    TicketProfile,
    "ticket_profile",
    &[("id", Words), ("name", Words), ("avatarUrl", WordsOrNull)],
);

impl TicketProfile {
    /// The profile of the line `at`, as `guild::tickets::ticket_types` reads it.
    pub fn sent_at(sent: &StrMap, at: usize) -> Map<String, Value> {
        line_sent::<Self>(sent, PROFILES, at)
    }
}

/// The line `at` of the list `name`, whose fields are those of `F`.
fn line_sent<F: PageForm>(sent: &StrMap, name: &str, at: usize) -> Map<String, Value> {
    let start = line_start("", name, at);
    let line: StrMap = sent
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix(&start)?.to_owned(), value.clone())))
        .collect();
    let mut form = Forms::new("");
    F::register_fields(&mut form);
    form.fill(&line, Method::POST);
    F::from_form(form).body(&line)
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
        ("webEnabled", Toggle),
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
            ("showIfField", Words),
            ("showIfValue", Words),
        ],
        lists: &[],
    }],
);

impl TicketKind {
    /// The kind of the line `at`, as the route reads it.
    pub fn sent_at(sent: &StrMap, at: usize) -> Map<String, Value> {
        let mut kind = line_sent::<Self>(sent, KINDS, at);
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
            // Without the answer it waits for, a question is asked to everyone.
            let asked = question["showIfField"].as_str().unwrap_or_default();
            let answer = question["showIfValue"].as_str().unwrap_or_default();
            let is_set = !asked.is_empty() && !answer.is_empty();
            let show_if = is_set.then(|| json!({ "fieldId": asked, "equals": [answer] }));
            question["showIf"] = json!(show_if);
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
