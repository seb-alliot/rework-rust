//! `/dashboard/{guild_id}/analytics/categories/{category_id}/{tab}`: the sheet of a
//! category of channels, as `CategoryModal.svelte`. It has an address of its own in
//! place of a window over the page, and keeps the period of the page it is opened
//! from.
mod answer;
mod curves;
mod opened_category;
mod texts;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use self::answer::Answer;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame, people::shown_members::MemberFiles, visit::member_visit::Visit,
};
use guild_analytics::channels::category_sheet;
use guild_core::modules::plan::FREE;
use opened_category::{Opened, Sheet};
use server_analytics_frame::{
    PATH,
    filters::{Asked, Settings},
    sections::FREE_DAYS,
};
use tools::{
    answers::route_answers::{path_with, query_in, read_long_answer_or_say},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/general/category_sheet.html";

const SUMMARY: &str = "resume";

const CHANNELS: &str = "salons";

const MEMBERS: &str = "membres";

const PICTURES: usize = 4;

/// The channels and the members of the summary.
const FIRST: usize = 5;

#[derive(Deserialize)]
pub struct InPath {
    category_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/category_sheet.html` shows.
#[derive(Serialize)]
struct CategoryPage {
    name: String,
    /// `None` when the bot didn't answer.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: &'static Texts,
}

pub async fn category_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { category_id, tab })) if is_discord_id(&category_id) => (category_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    let (shell, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let limit = (state.plan == FREE).then_some(FREE_DAYS);
    let settings = Settings::of(asked, visit.guild_id(), limit);
    let path = format!("/analytics/categories/{id}");
    let address = format!("{path}?{}", settings.period_query());
    let answer = read_long_answer_or_say::<Answer>(async {
        let category = path_with("category_id", &id)?;
        category_sheet::read(
            visit.engine(),
            visit.member.clone(),
            category,
            query_in(&address)?,
        )
        .await
    })
    .await;
    let here = link_to(visit.guild_id(), &path);
    let sheet = answer.as_ref().ok().map(|answer| {
        let files = MemberFiles::of(&visit, &state);
        let opened = Opened {
            guild_id: visit.guild_id(),
            files: &files,
            answer,
            today: Utc::now().with_timezone(&zone).date_naive(),
            here: &here,
        };
        opened.sheet(wanted.as_deref(), settings)
    });
    let page = CategoryPage {
        name: answer.as_ref().map_or_else(
            |_| text("anx_category_subtitle"),
            |answer| answer.name.clone(),
        ),
        sheet,
        refusal: answer.err(),
        text: kept_texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}
