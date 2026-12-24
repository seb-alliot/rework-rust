//! `/dashboard/{guild_id}/events/edit/{event_id}`: preparing an event before it
//! is published on Discord: its texts, where and when it happens, and the
//! questions of a quiz or the challenges of a CTF (`rows`). The bot saves the rest,
//! as it brings Discord up to date, and publishes.
mod answer;
mod questions_import;
mod rows;
mod sections;
mod texts;

use runique::{http::request::Request as Page, prelude::*};

use crate::common::response::Failure;
use crate::formulaires::events::{EventSettings, MESSAGES, Offered, QuestionsFile};
use crate::guild::custom_forms;
use crate::guild::events;
use crate::pages::dashboard::shared::route_answers::{path_with, query_in, read_answer};
use crate::pages::dashboard::staff::planning::clock::Clock;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, keeping},
        htmx_forms::{is_from_htmx, leaving_for, saved},
        member_visit::{Visit, render_page},
        page_links::link_to,
        refusal_texts,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use answer::{Answer, Event, Forms as SavedForms};
pub use questions_import::import_questions;
use rows::{ChallengeRow, QuestionRow};
pub use rows::{
    delete_challenge, delete_question, new_challenge, new_option, new_question, save_challenge,
    save_question,
};
use sections::{Launch, Seasonal, Tournament};

const TEMPLATE: &str = "pages/dashboard/moderation/event_editor.html";
/// The settings alone, for htmx.
const SETTINGS: &str = "pages/dashboard/moderation/_event_editor_settings.html";
/// Its place in the menu: the page of the events.
const PATH: &str = "/events";

/// What `pages/dashboard/moderation/event_editor.html` shows.
#[derive(Serialize)]
struct EditorPage {
    title: String,
    description: String,
    back: String,
    /// `None` when the bot doesn't answer, or doesn't know the event.
    event: Option<Edition>,
    /// Those of a quiz and of a CTF.
    questions: Option<Questions>,
    challenges: Vec<ChallengeRow>,
    text: Texts,
}

#[derive(Serialize)]
struct Questions {
    rows: Vec<QuestionRow>,
    file: QuestionsFile,
}

/// The settings of the event; one section of each line at most.
#[derive(Serialize)]
struct Edition {
    form: EventSettings,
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

pub async fn event_editor(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let event = read(&visit, &event_id).await;
    show(&engine, &visit, request, event, None).await
}

/// `POST /events/edit/{event_id}`
pub async fn save_event(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    save(engine, visit, request, false).await
}

/// `POST /events/edit/{event_id}/publish`: saved first, then published.
pub async fn publish_event(
    engine: Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    save(engine, visit, request, true).await
}

async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
    is_published: bool,
) -> Result<Response, Failure> {
    let Some(event_id) = event_in(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some(event) = read(&visit, &event_id).await else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let config = event.config();
    let form = with_choices(&request, &visit, &event).await;
    let mut form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, Some(event), Some(form)).await,
    };
    let zone = visit.timezone(&engine).await?;
    let sent = request.prisme.checked_data();
    let messages = sent.and_then(|sent| sent.get(MESSAGES)).cloned();
    let body = form.body(
        &event.edited(&config),
        &messages.unwrap_or_default(),
        |written_in, at| {
            let clock = Clock {
                zone,
                now: Utc::now(),
            };
            clock.elsewhere(Some(written_in)).instant(at)
        },
    );
    let path = format!("{PATH}/{event_id}");
    let mut written = visit.send_to_bot(Method::PATCH, &path, &body).await;
    if written.is_ok() && is_published {
        let publish = format!("{path}/publish");
        let nothing = serde_json::json!({});
        written = visit.send_to_bot(Method::POST, &publish, &nothing).await;
    }
    if let Err(refusal) = written {
        form.forms_mut().errors.push(refusal_texts::why(refusal));
        return show(&engine, &visit, request, Some(event), Some(form)).await;
    }
    if is_published {
        success!(request.notices => text("eve_published_toast"));
        let after = event.after_publishing(visit.guild_id());
        return Ok(leaving_for(&request, &after));
    }
    if is_from_htmx(&request.headers) {
        let event = read(&visit, &event_id).await;
        let part = show(&engine, &visit, request, event, None).await?;
        return Ok(saved(part));
    }
    success!(request.notices => text("eve_saved_toast"));
    Ok(Redirect::to(&address_of(visit.guild_id(), &event_id)).into_response())
}

fn address_of(guild_id: &str, event_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/edit/{event_id}"))
}

/// The event of the address; `None` for what can't be a part of one.
fn event_in(request: &Page) -> Option<String> {
    let id = request.get_path("event_id")?;
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!id.is_empty() && id.chars().all(is_plain)).then(|| id.to_string())
}

async fn read(visit: &Visit, event_id: &str) -> Option<Event> {
    let answer = read_answer::<Answer>(async {
        let path = path_with("event_id", event_id)?;
        events::reading::read_one(visit.engine(), visit.member.clone(), path).await
    });
    answer.await.and_then(|answer| answer.event)
}

/// The page, or its settings for htmx. `sent`: the settings as they were sent.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    event: Option<Event>,
    sent: Option<EventSettings>,
) -> Result<Response, Failure> {
    let shell = page_frame::load(engine, &visit.member, PATH);
    let (shell, zone) = tokio::join!(shell, visit.timezone(engine));
    let (Some((shell, _)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_htmx = is_from_htmx(&request.headers);
    let mut page = EditorPage {
        title: event.as_ref().map_or_else(
            || text("eve_custom_editor_title"),
            |event| event.title.clone(),
        ),
        description: event.as_ref().map_or_else(String::new, |event| {
            let kind = sections::kind_label(&event.kind);
            text_with("eve_editor_desc", &[("type", &kind)])
        }),
        back: link_to(visit.guild_id(), PATH),
        event: None,
        questions: None,
        challenges: Vec::new(),
        text: texts(texts::TEXTS),
    };
    if let Some(event) = event {
        let form = match sent {
            Some(sent) => sent,
            None => {
                let config = event.config();
                let mut form = with_choices(&request, visit, &event).await;
                form.show(&event.edited(&config), &zone);
                form
            }
        };
        if !is_htmx {
            page.questions = (event.kind == "QUIZ").then(|| Questions {
                rows: QuestionRow::of_event(&request, &event, visit.guild_id()),
                file: request.form(QuestionsFile::NAME),
            });
            if event.kind == "CTF" {
                page.challenges = ChallengeRow::of_event(&request, &event, visit).await;
            }
        }
        page.event = Some(Edition::of(form, &event, visit.guild_id()));
    }
    let (template, shell) = if is_htmx {
        (SETTINGS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "editor", &page))
}

/// The form with what its lists offer.
async fn with_choices(request: &Page, visit: &Visit, event: &Event) -> EventSettings {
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
        form_choices::text_channels(visit),
        form_choices::roles(visit),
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
        channels: named(keeping(channels.unwrap_or_default(), &channels_in_use, "#")),
        roles: named(keeping(roles.unwrap_or_default(), &roles_in_use, "@")),
        forms: named(keeping(forms, &[&event.form_id], "")),
        reminders: sections::reminders(),
    });
    if event.kind == "EGG_HUNT" {
        form.name_no_channel();
    }
    form
}

/// `(id, name)`, without the empty ones: a list has its own way to pick none.
fn named(choices: Vec<Choice>) -> Vec<(String, String)> {
    choices
        .into_iter()
        .filter(|choice| !choice.id.is_empty())
        .map(|Choice { id, name }| (id, name))
        .collect()
}

impl Edition {
    fn of(form: EventSettings, event: &Event, guild_id: &str) -> Self {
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

impl Event {
    /// Its players are on it.
    fn is_live(&self) -> bool {
        self.status == "ONGOING"
    }

    /// The page it is run from.
    fn control(&self, guild_id: &str) -> String {
        link_to(guild_id, &format!("{PATH}/control/{}", self.id))
    }

    /// Where the member goes once it is published.
    fn after_publishing(&self, guild_id: &str) -> String {
        if self.has_registrations() || self.is_seasonal() {
            self.control(guild_id)
        } else {
            link_to(guild_id, PATH)
        }
    }
}
