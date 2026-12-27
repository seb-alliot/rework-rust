//! `/dashboard/{guild_id}/members/{user_id}`: the sheet of a member, as
//! `MemberProfile.svelte`. Who they are in its column, four sections beside it,
//! by `?section=`. Their detailed file is `member_case`.
mod activity;
pub mod case_file;
mod climate;
mod dates;
mod identity;
mod key_dates;
mod messages;
mod routes;
mod texts;
mod timeline;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use self::{
    activity::{Chip, Curve, Relations, RiskCard, Statistics, Summary, tiles},
    case_file::{CaseFile, LinkedAccount},
    climate::ClimateCard,
    identity::{Attributes, Identity},
    key_dates::ShownDate,
    timeline::Timeline,
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::{Visit, render_page},
};
use guild_members::member_file::member_profile;
use server_analytics_frame::drawing::member_curve;
use tools::{
    answers::route_answers::{path_with, query_in, read_answer},
    figures::{measures::PageTab, tiles::KpiTile},
    forms::htmx_forms::{is_from_htmx, leaving_for},
    page::page_links::link_to,
    writing::translated_texts::{Texts, text, texts},
};

const TEMPLATE: &str = "pages/dashboard/moderation/member_sheet.html";
/// The section picked alone.
const PART: &str = "pages/dashboard/moderation/_member_sheet_content.html";
/// The timeline alone, to add under the one already shown.
const TIMELINE_PART: &str = "pages/dashboard/moderation/member_sheet_timeline.html";
const PATH: &str = "/members";
const SUMMARY: &str = "summary";
const TIMELINE: &str = "timeline";
const MESSAGES: &str = "messages";
const RELATIONS: &str = "relations";
const PROFILE: &str = "profile";
const SECTIONS: [(&str, &str); 5] = [
    (SUMMARY, "mcm_tab_summary"),
    (TIMELINE, "mp_timeline_title"),
    // For who moderates: what the members wrote.
    (MESSAGES, "mp_messages"),
    (RELATIONS, "fiche_tab_relations"),
    (PROFILE, "fiche_group_profile"),
];

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    section: Option<String>,
    /// Of the timeline: its category, and the date it stops at.
    category: Option<String>,
    before: Option<String>,
    /// Asks for the timeline alone.
    part: Option<String>,
    /// How the curve is drawn.
    #[serde(flatten)]
    curve: member_curve::Asked,
}

/// What `pages/dashboard/moderation/member_sheet.html` shows.
#[derive(Serialize)]
struct SheetPage {
    id: String,
    back: String,
    /// `None` when the bot doesn't know them, or doesn't answer.
    sheet: Option<Sheet>,
    /// Said in place of the sheet.
    why_not: String,
    text: Texts,
}

#[derive(Serialize)]
struct Sheet {
    identity: Identity,
    may_moderate: bool,
    /// The detailed file; a tab goes after it.
    case: String,
    note: Option<String>,
    risk: Option<RiskCard>,
    signals: Vec<Chip>,
    sections: Vec<PageTab>,
    /// One of the five, by the section.
    summary: Option<SummarySection>,
    /// Where their messages are looked for.
    messages: Option<String>,
    timeline: Option<Timeline>,
    relations: Option<RelationsSection>,
    attributes: Option<Attributes>,
}

#[derive(Serialize)]
struct SummarySection {
    tiles: Vec<KpiTile>,
    key_dates: Vec<ShownDate>,
    curve: Option<Curve>,
    climate: Option<ClimateCard>,
}

#[derive(Serialize)]
struct RelationsSection {
    /// `None` when the statistics can't be read.
    talks: Option<Relations>,
    linked: Vec<ShownAccount>,
}

#[derive(Serialize)]
struct ShownAccount {
    member: ShownMember,
    status: String,
}

#[derive(Serialize)]
struct TimelinePart {
    timeline: Timeline,
    text: Texts,
}

pub async fn member_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let user_id = match in_path {
        Ok(Path(InPath { user_id })) if is_discord_id(&user_id) => user_id,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked: Asked = request.query().unwrap_or_default();
    let here = link_to(visit.guild_id(), &format!("{PATH}/{user_id}"));
    if asked.part.is_some() {
        let zone = visit.timezone(&engine).await?;
        let part = TimelinePart {
            timeline: Timeline::ask(&visit, &user_id, &asked, &here, &zone).await,
            text: texts(texts::TEXTS),
        };
        return Ok(visit.show_part(TIMELINE_PART, "sheet", &part).await);
    }

    let reads_messages = visit.member.access.can_moderate();
    let sections = SECTIONS
        .iter()
        .filter(|(id, _)| *id != MESSAGES || reads_messages);
    let section = sections
        .clone()
        .map(|(id, _)| *id)
        .find(|id| asked.section.as_deref() == Some(*id))
        .unwrap_or(SUMMARY);
    let zone = visit.timezone(&engine).await?;
    let (file_path, summary_path) = (
        // The banner is asked for by the page once shown: see `Identity::banner_from`.
        format!("{PATH}/{user_id}?banner=later"),
        format!(
            "{PATH}/{user_id}/summary?days=90&tz={}",
            urlencoding::encode(zone.name())
        ),
    );
    let (shell, file, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.ask_bot_or_why::<CaseFile>(&file_path),
        read_answer::<activity::Answer>(async {
            member_profile::read_summary(
                visit.engine(),
                visit.member.clone(),
                path_with("user_id", &user_id)?,
                query_in(&summary_path)?,
            )
            .await
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (sheet, why_not) = match file {
        Err(refusal) if refusal.status == StatusCode::NOT_FOUND => {
            (None, text("mp_not_found_desc"))
        }
        Err(_) => (None, text("mp_load_error")),
        Ok(file) => {
            let timeline = if section == TIMELINE {
                Some(Timeline::ask(&visit, &user_id, &asked, &here, &zone).await)
            } else {
                None
            };
            let files = MemberFiles::of(&visit, &state);
            let answer = answer.unwrap_or_default();
            let (statistics, climate) = (answer.insights, answer.climate);
            let profile = file.profile.as_ref();
            let recorded = profile.map_or(0, |profile| profile.message_count);
            let sheet = Sheet {
                identity: Identity::of(&user_id, &file, visit.guild_id(), &zone),
                may_moderate: state.may_settle("members", visit.member.access),
                case: format!("{here}/case"),
                note: profile
                    .and_then(|profile| profile.moderator_note.clone())
                    .filter(|note| !note.is_empty()),
                risk: statistics.as_ref().map(Statistics::risk_card),
                signals: answer
                    .summary
                    .as_ref()
                    .map(Summary::chips)
                    .unwrap_or_default(),
                sections: sections
                    .map(|(id, label)| PageTab {
                        label: text(label),
                        icon: "",
                        href: format!("{here}?section={id}"),
                        active: *id == section,
                    })
                    .collect(),
                timeline,
                messages: (section == MESSAGES).then(|| format!("{here}/messages")),
                relations: (section == RELATIONS).then(|| RelationsSection {
                    talks: statistics
                        .as_ref()
                        .map(|known| known.relations(visit.guild_id(), &files)),
                    linked: file
                        .linked_accounts
                        .iter()
                        .map(|account| shown_account(account, &files))
                        .collect(),
                }),
                attributes: (section == PROFILE).then(|| Attributes::of(&file)),
                summary: (section == SUMMARY).then(|| SummarySection {
                    curve: statistics
                        .as_ref()
                        .map(|known| known.curve(asked.curve, &here)),
                    key_dates: answer
                        .summary
                        .as_ref()
                        .map(|summary| summary.key_dates(&zone))
                        .unwrap_or_default(),
                    tiles: tiles(answer.summary, statistics.as_ref(), recorded),
                    climate: climate.map(|climate| climate.card(&zone)),
                }),
            };
            (Some(sheet), String::new())
        }
    };
    let page = SheetPage {
        back: link_to(visit.guild_id(), PATH),
        id: user_id,
        sheet,
        why_not,
        text: texts(texts::TEXTS),
    };
    let template = match (&page.sheet, is_from_htmx(&request.headers)) {
        (Some(_), true) => PART,
        // The page says why there is no sheet.
        (None, true) => {
            let address = format!("{here}?section={section}");
            return Ok(leaving_for(&request, &address));
        }
        _ => TEMPLATE,
    };
    Ok(render_page(request, template, Some(&shell), "page", &page))
}

fn shown_account(account: &LinkedAccount, files: &MemberFiles<'_>) -> ShownAccount {
    ShownAccount {
        member: files.show(
            &account.user_id,
            account.user_tag.as_deref(),
            account.avatar_url.as_deref(),
        ),
        status: text(if account.status == "VALIDATED" {
            "mp_linked_validated"
        } else {
            "mp_linked_pending"
        }),
    }
}
