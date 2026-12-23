//! `/dashboard/{guild_id}/events/edit/{event_id}`: preparing an event before it
//! is published on Discord: its texts, where and when it happens, and the
//! questions of a quiz or the challenges of a CTF. The bot saves and publishes.
mod answer;
mod sections;
mod texts;

use runique::prelude::serde_json::{Value, json};
use runique::{axum::extract::rejection::PathRejection, prelude::*};

use crate::common::response::Failure;
use crate::guild::custom_forms;
use crate::guild::events;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use answer::{Answer, Event, Forms};
use sections::{Advent, Announcement, Challenge, Hunt, Launch, Question, Tournament};

const TEMPLATE: &str = "pages/dashboard/moderation/event_editor.html";
/// Its place in the menu: the page of the events.
const PATH: &str = "/events";

#[derive(Deserialize)]
pub struct InPath {
    event_id: String,
}

/// What `pages/dashboard/moderation/event_editor.html` shows.
#[derive(Serialize)]
struct EditorPage {
    title: String,
    description: String,
    back: String,
    /// The module a tournament with several stages is run in.
    tournaments: String,
    /// `None` when the bot doesn't answer, or doesn't know the event.
    event: Option<Form>,
    text: Texts,
}

/// The event as its form holds it; one section of each line at most.
#[derive(Serialize)]
struct Form {
    id: String,
    title: String,
    description: String,
    /// What the form sends besides its fields, in JSON: the settings it has no
    /// field for stay as they are.
    body: String,
    tournament: Option<Tournament>,
    advent: Option<Advent>,
    hunt: Option<Hunt>,
    /// Where a seasonal one is played, or announced.
    channel: String,
    announcement: Option<Announcement>,
    launch: Option<Launch>,
    is_ctf: bool,
    challenges: Vec<Challenge>,
    is_quiz: bool,
    questions: Vec<Question>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    forms: Vec<Choice>,
    publish: String,
    /// Where the member goes once it is published.
    after_publishing: String,
    /// The page where a published one is followed.
    followed: Option<Followed>,
}

#[derive(Serialize)]
struct Followed {
    label: String,
    icon: &'static str,
    href: String,
}

pub async fn event_editor(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Ok(Path(InPath { event_id })) = in_path else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // It becomes a part of an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if event_id.is_empty() || !event_id.chars().all(is_plain) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let (shell, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            events::reading::read_one(
                visit.engine(),
                visit.member.clone(),
                path_with("event_id", &event_id)?,
            )
            .await
        }),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let event = answer.and_then(|answer| answer.event);
    let kind = event
        .as_ref()
        .map(|event| sections::kind_label(&event.kind));
    let page = EditorPage {
        title: event.as_ref().map_or_else(
            || text("eve_custom_editor_title"),
            |event| event.title.clone(),
        ),
        description: kind
            .map(|kind| text_with("eve_editor_desc", &[("type", &kind)]))
            .unwrap_or_default(),
        back: link_to(visit.guild_id(), PATH),
        tournaments: link_to(visit.guild_id(), "/tournaments"),
        event: match event {
            Some(event) => Some(Form::of(event, &visit).await),
            None => None,
        },
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "editor", &page).await)
}

impl Form {
    async fn of(event: Event, visit: &Visit) -> Self {
        let has_registrations = event.has_registrations();
        let is_seasonal = event.is_seasonal();
        let forms = async {
            if !has_registrations {
                return Vec::new();
            }
            let forms = read_answer::<Forms>(async {
                custom_forms::read(
                    visit.engine(),
                    visit.member.clone(),
                    query_in("/custom-forms")?,
                )
                .await
            })
            .await;
            forms.map(|answer| answer.forms).unwrap_or_default()
        };
        let (channels, roles, forms) = tokio::join!(
            form_choices::text_channels(visit),
            form_choices::roles(visit),
            forms,
        );
        let config = event.config();
        let guild_id = visit.guild_id();
        let control = link_to(guild_id, &format!("/events/control/{}", event.id));
        let is_tournament = event.kind == "TOURNAMENT";
        let is_draft = event.status == "DRAFT";

        let hunt = (event.kind == "EGG_HUNT").then(|| Hunt::of(&config));
        let advent = (event.kind == "ADVENT").then(|| Advent::of(&config));
        let hidden_in: Vec<Option<String>> = hunt
            .iter()
            .flat_map(|hunt| hunt.channels.iter().cloned().map(Some))
            .collect();
        let mut saved_channels = vec![&event.channel_id, &event.announcement_channel_id];
        saved_channels.extend(hidden_in.iter());
        let reward_roles: Vec<Option<String>> = event
            .ctf_challenges
            .iter()
            .map(|challenge| challenge.role_id_reward.clone())
            .chain(
                advent
                    .iter()
                    .map(|advent| Some(advent.completion_role.clone())),
            )
            .chain(hunt.iter().map(|hunt| Some(hunt.goal_role.clone())))
            .filter(|role| role.as_ref().is_some_and(|id| !id.is_empty()))
            .collect();

        Self {
            body: event.body(&config).to_string(),
            tournament: is_tournament.then(|| Tournament::of(&config, event.status == "ONGOING")),
            announcement: (has_registrations && !is_seasonal)
                .then(|| Announcement::of(&event, &config)),
            launch: (!has_registrations && !is_seasonal).then(|| Launch::of(&event)),
            is_ctf: event.kind == "CTF",
            challenges: event.ctf_challenges.iter().map(Challenge::of).collect(),
            is_quiz: event.kind == "QUIZ",
            questions: event.questions.iter().map(Question::of).collect(),
            advent,
            hunt,
            channel: event.channel_id.clone().unwrap_or_default(),
            channels: keeping(channels.unwrap_or_default(), &saved_channels, "#"),
            roles: keeping(
                roles.unwrap_or_default(),
                &reward_roles.iter().collect::<Vec<_>>(),
                "@",
            ),
            forms: keeping(forms, &[&event.form_id], ""),
            publish: text(if is_draft {
                "eve_btn_publish_discord"
            } else {
                "eve_btn_republish"
            }),
            after_publishing: if has_registrations || is_seasonal {
                control.clone()
            } else {
                link_to(guild_id, PATH)
            },
            followed: (has_registrations && !is_draft).then(|| Followed {
                label: text(if is_tournament {
                    "ev_btn_manage_tournament"
                } else {
                    "ev_btn_registrations"
                }),
                icon: if is_tournament { "trophy" } else { "users" },
                href: control,
            }),
            description: event.description.unwrap_or_default(),
            title: event.title,
            id: event.id,
        }
    }
}

impl Event {
    /// What is sent whatever the form holds. The trigger goes with every
    /// save: the bot arms it again when it is absent.
    fn body(&self, config: &Value) -> Value {
        let mut body = json!({
            "config": config,
            "triggerType": self.trigger_type,
            "triggerValue": self.trigger_value,
        });
        // A list emptied in the form must be emptied on the server too.
        match self.kind.as_str() {
            "QUIZ" => body["questions"] = json!([]),
            "CTF" => body["ctfChallenges"] = json!([]),
            _ => {}
        }
        body
    }
}
