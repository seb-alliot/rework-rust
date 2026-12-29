//! `/dashboard/{guild_id}/analytics/channels/{channel_id}/{tab}`: the sheet of a
//! channel, as `ChannelDetailsModal.svelte`. It has an address of its own in place
//! of a window over the page; the names of the channels lead to it.
mod answer;
pub mod auto_clean;
mod days;
mod messages;
mod opened_channel;
mod settings;
mod summary;
mod tabs;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::{serde_json::json, *},
};

use self::answer::Answer;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame, people::shown_members::MemberFiles, visit::member_visit::Visit,
};
use guild_analytics::channels;
use opened_channel::{Opened, Sheet};
use server_analytics_frame::{PATH, drawing::sheet_parts::Asked};
use tools::{
    answers::route_answers::{path_of, query_in, read_long_answer_or_say},
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/dashboard/general/channel_sheet.html";

/// The periods the bot reads, in days.
const PERIODS: [(&str, &str); 3] = [
    ("7", "chd_days_7"),
    ("30", "chd_days_30"),
    ("90", "chd_days_90"),
];

const USUAL_PERIOD: &str = "30";

const SUMMARY: &str = "resume";

const ACTIVITY: &str = "activite";

const PEOPLE: &str = "membres";

const CONTENT: &str = "contenu";

const MODERATION: &str = "moderation";

const SETTINGS: &str = "config";

const PICTURES: usize = 4;

#[derive(Deserialize)]
pub struct InPath {
    channel_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/channel_sheet.html` shows.
#[derive(Serialize)]
struct ChannelPage {
    name: String,
    /// `None` when it couldn't be read.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: &'static Texts,
}

pub async fn channel_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { channel_id, tab })) if is_discord_id(&channel_id) => (channel_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    let period = PERIODS
        .iter()
        .map(|(days, _)| *days)
        .find(|days| asked.days.as_deref() == Some(*days))
        .unwrap_or(USUAL_PERIOD);
    let (shell, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let path = format!(
        "/analytics/channels/{id}?days={period}&tz={}",
        runique::urlencoding::encode(zone.name())
    );
    let answer = read_long_answer_or_say::<Answer>(async {
        channels::channel_sheet::read(
            visit.engine(),
            visit.member.clone(),
            path_of(json!([visit.guild_id(), &id]))?,
            query_in(&path)?,
        )
        .await
    })
    .await;
    let name = answer
        .as_ref()
        .ok()
        .and_then(|answer| answer.channel.as_ref())
        .map_or_else(|| id.clone(), |channel| channel.name.clone());
    let here = link_to(visit.guild_id(), &format!("/analytics/channels/{id}"));
    let sheet = match &answer {
        Err(_) => None,
        Ok(answer) => {
            let files = MemberFiles::of(&visit, &state);
            let opened = Opened {
                visit: &visit,
                files: &files,
                zone: &zone,
                answer,
                id: &id,
                here: &here,
                period,
            };
            Some(opened.sheet(wanted.as_deref(), asked).await)
        }
    };
    let page = ChannelPage {
        name: format!("#{name}"),
        sheet,
        refusal: answer.err(),
        text: kept_texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}
