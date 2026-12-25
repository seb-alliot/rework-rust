//! The event being prepared, as its form shows it.
use runique::{http::request::Request as Page, prelude::*};

use super::{address_of, sections};
use crate::{
    answer::{Event, Forms as SavedForms},
    rows::QuestionRow,
    sections::{Launch, Seasonal, Tournament},
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_custom_forms as custom_forms;
use guild_events::formulaires::{EventSettings, Offered, QuestionsFile};
use tools::{
    answers::route_answers::{query_in, read_answer},
    forms::form_choices::{Choice, with_missing_choices},
    page::page_links::link_to,
    writing::translated_texts::text,
};

#[derive(Serialize)]
pub(super) struct Questions {
    pub(super) rows: Vec<QuestionRow>,
    pub(super) file: QuestionsFile,
}

/// The settings of the event; one section of each line at most.
#[derive(Serialize)]
pub(super) struct Edition {
    pub(super) form: EventSettings,
    address: String,
    is_live: bool,
    is_ctf: bool,
    tournament: Option<Tournament>,
    seasonal: Option<Seasonal>,
    announcement: Option<Announcement>,
    launch: Option<Launch>,
    /// The module a tournament with several stages is run in.
    tournaments: String,
    publish: String,
    /// The page where a published one is followed.
    followed: Option<Followed>,
}

/// Where an event with registrations is announced, and how one signs up.
#[derive(Serialize)]
struct Announcement {
    is_custom: bool,
    /// What the form says of a tournament played in teams.
    is_tournament: bool,
    is_for_teams: bool,
}

#[derive(Serialize)]
struct Followed {
    label: String,
    icon: &'static str,
    href: String,
}

/// The form with what its lists offer.
pub(super) async fn with_choices(request: &Page, visit: &Visit, event: &Event) -> EventSettings {
    let forms = async {
        if !event.has_registrations() {
            return Vec::new();
        }
        let forms = read_answer::<SavedForms>(async {
            custom_forms::read(
                visit.engine(),
                visit.member.clone(),
                query_in("/custom-forms")?,
            )
            .await
        });
        forms.await.map(|answer| answer.forms).unwrap_or_default()
    };
    let (channels, roles, forms) = tokio::join!(
        server_choices::text_channels(visit),
        server_choices::roles(visit),
        forms,
    );
    let config = event.config();
    let saved = |name: &str| {
        let id = config[name].as_str().filter(|id| !id.is_empty());
        id.map(str::to_string)
    };
    let hidden_in = config["channelIds"].as_array().into_iter().flatten();
    let hidden_in: Vec<Option<String>> = hidden_in
        .map(|id| id.as_str().map(str::to_string))
        .collect();
    let mut channels_in_use = vec![&event.channel_id, &event.announcement_channel_id];
    channels_in_use.extend(&hidden_in);
    let roles_in_use = [saved("completionRoleId"), saved("goalRoleId")];
    let roles_in_use: Vec<_> = roles_in_use.iter().collect();

    let mut form = request.form::<EventSettings>(EventSettings::NAME);
    form.offer(Offered {
        channels: named(with_missing_choices(
            channels.unwrap_or_default(),
            &channels_in_use,
            "#",
        )),
        roles: named(with_missing_choices(
            roles.unwrap_or_default(),
            &roles_in_use,
            "@",
        )),
        forms: named(with_missing_choices(forms, &[&event.form_id], "")),
        reminders: sections::reminders(),
    });
    if event.kind == "EGG_HUNT" {
        form.name_no_channel();
    }
    form
}

/// `(id, name)`, without the empty ones: a list has its own way to pick none.
pub(super) fn named(choices: Vec<Choice>) -> Vec<(String, String)> {
    choices
        .into_iter()
        .filter(|choice| !choice.id.is_empty())
        .map(|Choice { id, name }| (id, name))
        .collect()
}

impl Edition {
    pub(super) fn of(form: EventSettings, event: &Event, guild_id: &str) -> Self {
        let has_registrations = event.has_registrations();
        let is_seasonal = event.is_seasonal();
        let is_tournament = event.kind == "TOURNAMENT";
        let is_draft = event.status == "DRAFT";
        let is_live = event.is_live();
        Self {
            address: address_of(guild_id, &event.id),
            is_live,
            is_ctf: event.kind == "CTF",
            tournament: is_tournament.then(|| Tournament::of(&form, is_live)),
            seasonal: is_seasonal.then(|| Seasonal::of(&form, event)),
            announcement: has_registrations.then(|| Announcement {
                is_custom: event.kind == "CUSTOM",
                is_tournament,
                is_for_teams: form.is_for_teams(),
            }),
            launch: (!has_registrations && !is_seasonal).then(|| Launch::of(&form, event)),
            tournaments: link_to(guild_id, "/tournaments"),
            publish: text(if is_draft {
                "eve_btn_publish_discord"
            } else {
                "eve_btn_republish"
            }),
            followed: (has_registrations && !is_draft).then(|| Followed {
                label: text(if is_tournament {
                    "ev_btn_manage_tournament"
                } else {
                    "ev_btn_registrations"
                }),
                icon: if is_tournament { "trophy" } else { "users" },
                href: event.control(guild_id),
            }),
            form,
        }
    }
}
