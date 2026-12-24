//! The tab « Suivi »: the cases of the member the cell follows, and its notes on
//! them. The bot traces each reading: what a case or a file holds is only asked on
//! a click, and drawn alone.
use chrono_tz::Tz;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Case, PATH, WELLBEING};
use crate::{
    bot::relay::Refusal,
    common::{format::is_discord_id, request::JsonBody, response::Failure},
    guild::{access::Own, wellbeing::profile_changes},
    pages::dashboard::shared::{
        htmx_forms::{check_token, is_from_htmx, refused, saying},
        local_dates::{LocalDate, Written},
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        refusal_texts,
        route_answers::{path_with, read_answer_or_why},
        translated_texts::{Texts, text, texts},
    },
};

const PART: &str = "pages/dashboard/moderation/_member_followed.html";
/// The refusal of a session opened too long ago to read the cases.
const SIGN_IN_AGAIN: &str = "WELLBEING_REAUTH";
const TEXTS: &[&str] = &[
    "wb_discreet_reveal",
    "wb_profiles_no_note",
    "wb_profiles_sensitive_badge",
    "wb_profiles_sensitive_reveal",
    "wb_reauth_action",
    "wb_reauth_desc",
];

/// What the tab shows before anything is asked.
#[derive(Serialize)]
pub struct Wellbeing {
    /// Under an emergency access, it is only read.
    may_write: bool,
    /// Their own file: a note there would be hidden from who writes it.
    is_own: bool,
    cell: String,
    /// Where what is asked and written goes.
    here: String,
    must_sign_in: bool,
    cases: Vec<Followed>,
}

/// `/wellbeing/cases`, and `/wellbeing/cases/{id}` for the case opened.
#[derive(Deserialize)]
struct Cases {
    cases: Vec<Header>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    id: String,
    title: String,
    status: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Opened {
    item: Item,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(flatten)]
    header: Header,
    created_by_name: Option<String>,
    summary: String,
    #[serde(default)]
    notes: Vec<Note>,
}

/// `/wellbeing/profiles/{id}`: `None` until a first note is written.
#[derive(Deserialize)]
struct OpenedFile {
    profile: Option<File>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    notes: Vec<Note>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    author_name: String,
    content: String,
    #[serde(default)]
    sensitive: bool,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Followed {
    id: String,
    title: String,
    status: String,
    date: LocalDate,
    /// Once it is opened.
    content: Option<Content>,
}

#[derive(Serialize)]
struct Content {
    author: Option<String>,
    summary: String,
    notes: Vec<ShownNote>,
}

#[derive(Serialize)]
struct ShownNote {
    author: String,
    date: LocalDate,
    content: String,
    is_sensitive: bool,
}

/// What `_member_followed.html` draws: one of them.
#[derive(Default, Serialize)]
struct Part {
    here: String,
    must_sign_in: bool,
    case: Option<Followed>,
    /// The notes of the file, once asked.
    notes: Option<Vec<ShownNote>>,
    /// The note just written, under those.
    added: Option<ShownNote>,
    text: Texts,
}

fn asks_to_sign_in(refusal: &Refusal) -> bool {
    refusal.code.as_deref() == Some(SIGN_IN_AGAIN)
}

impl Header {
    fn shown(self, zone: &Tz) -> Followed {
        Followed {
            status: match self.status.as_str() {
                "OPEN" => text("wb_status_open"),
                "MONITORING" => text("wb_status_monitoring"),
                "CLOSED" => text("wb_status_closed"),
                _ => self.status,
            },
            date: LocalDate::of(&self.created_at, Written::DayAndTime, zone),
            id: self.id,
            title: self.title,
            content: None,
        }
    }
}

impl Note {
    fn shown(self, zone: &Tz) -> ShownNote {
        ShownNote {
            date: LocalDate::of(&self.created_at, Written::DayAndTime, zone),
            author: self.author_name,
            content: self.content,
            is_sensitive: self.sensitive,
        }
    }
}

fn shown(notes: Vec<Note>, zone: &Tz) -> Vec<ShownNote> {
    notes.into_iter().map(|note| note.shown(zone)).collect()
}

impl Wellbeing {
    pub async fn ask(case: &Case<'_>, may_write: bool) -> Self {
        let path = format!("/{WELLBEING}/cases?subjectUserId={}", case.id);
        let answer = case.visit.ask_bot_or_why::<Cases>(&path).await;
        Self {
            may_write,
            is_own: case.visit.member.session.user_id == case.id,
            cell: link_to(
                case.visit.guild_id(),
                &format!("/{WELLBEING}?profile={}", case.id),
            ),
            here: case.tab(WELLBEING),
            must_sign_in: matches!(&answer, Err(refusal) if asks_to_sign_in(refusal)),
            // As a member without a case: the bot refuses who isn't in the cell.
            cases: answer
                .map(|answer| answer.cases)
                .unwrap_or_default()
                .into_iter()
                .map(|header| header.shown(case.zone))
                .collect(),
        }
    }
}

/// The member of the address, and the tab.
fn followed(visit: &Visit, request: &Page) -> Option<(String, String)> {
    let id = request.get_path("user_id")?;
    is_discord_id(id).then(|| {
        let path = format!("{PATH}/{id}/case/{WELLBEING}");
        (id.to_string(), link_to(visit.guild_id(), &path))
    })
}

fn draw(request: Page, here: String, part: Part) -> Response {
    let part = Part {
        here,
        text: texts(TEXTS),
        ..part
    };
    render_page(request, PART, None, "part", &part)
}

/// Asks to sign in again, whatever was to be drawn.
fn sign_in_again(request: Page, here: String) -> Response {
    let part = Part {
        must_sign_in: true,
        ..Default::default()
    };
    let mut response = draw(request, here, part);
    let headers = response.headers_mut();
    headers.insert(
        "hx-retarget",
        HeaderValue::from_static("#wellbeing-sign-in"),
    );
    headers.insert("hx-reswap", HeaderValue::from_static("innerHTML"));
    response
}

/// The part made from what was `read`, or why there is none.
fn answer<T>(
    request: Page,
    here: String,
    read: Result<T, Refusal>,
    part: impl FnOnce(T) -> Part,
) -> Result<Response, Failure> {
    match read {
        Ok(read) => Ok(draw(request, here, part(read))),
        Err(refusal) if asks_to_sign_in(&refusal) => Ok(sign_in_again(request, here)),
        Err(refusal) => Err(Failure::refused(
            refusal.status,
            &text("toast_wb_load_failed"),
        )),
    }
}

/// `GET /members/{user_id}/case/wellbeing/cases/{case_id}`: what a case holds.
pub async fn open_case(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((_, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let zone = visit.timezone(&engine).await?;
    let id = urlencoding::encode(request.get_path("case_id").unwrap_or_default()).into_owned();
    let opened = visit
        .ask_bot_or_why::<Opened>(&format!("/{WELLBEING}/cases/{id}"))
        .await;
    answer(request, here, opened, |Opened { item }| Part {
        case: Some(Followed {
            content: Some(Content {
                author: item.created_by_name,
                summary: item.summary,
                notes: shown(item.notes, &zone),
            }),
            ..item.header.shown(&zone)
        }),
        ..Default::default()
    })
}

/// `GET /members/{user_id}/case/wellbeing/notes`: those of their file.
pub async fn open_notes(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some((id, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&here).into_response());
    }
    let zone = visit.timezone(&engine).await?;
    let opened = visit
        .ask_bot_or_why::<OpenedFile>(&format!("/{WELLBEING}/profiles/{id}"))
        .await;
    answer(request, here, opened, |OpenedFile { profile }| Part {
        notes: Some(shown(
            profile.map(|file| file.notes).unwrap_or_default(),
            &zone,
        )),
        ..Default::default()
    })
}

/// `POST /members/{user_id}/case/wellbeing/notes`: a note on them. The page only
/// takes it when it shows the others: `revealed` is sent with them. Sealing it needs
/// the file it goes in, so the route checks and writes it, not a Runique form.
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Added {
        note: Note,
    }
    check_token(&request)?;
    let Some((id, here)) = followed(&visit, &request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let sent = |name: &str| {
        let sent = request.prisme.checked_data()?.get(name)?;
        Some(sent.trim().to_string())
    };
    let is_revealed = sent("revealed").is_some();
    let body: Value = json!({
        "content": sent("content"),
        "subjectName": sent("subjectName"),
        "sensitive": sent("sensitive").is_some(),
    });
    let added = read_answer_or_why::<Added>(async {
        let member = Own(visit.member.clone());
        let subject = path_with("subject_user_id", &id)?;
        profile_changes::add_note(visit.engine(), member, subject, JsonBody(body)).await
    })
    .await;
    let is_from_htmx = is_from_htmx(&request.headers);
    let note = match added {
        Ok(added) => added.note,
        Err(refusal) if is_from_htmx && asks_to_sign_in(&refusal) => {
            return Ok(sign_in_again(request, here));
        }
        Err(refusal) => {
            let why = Failure::refused(refusal.status, &refusal_texts::why(refusal));
            return Ok(refused(&request, why, &here).await);
        }
    };
    let said = text("toast_wb_note_saved");
    if !is_from_htmx {
        success!(request.notices => said);
        return Ok(Redirect::to(&here).into_response());
    }
    if !is_revealed {
        return Ok(saying(StatusCode::NO_CONTENT.into_response(), &said));
    }
    let zone = visit.timezone(&engine).await?;
    let part = Part {
        added: Some(note.shown(&zone)),
        ..Default::default()
    };
    Ok(saying(draw(request, here, part), &said))
}
