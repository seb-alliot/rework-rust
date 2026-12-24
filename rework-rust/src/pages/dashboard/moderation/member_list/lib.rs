//! `/dashboard/{guild_id}/members`: the server's members, searched and sorted by
//! the bot. Each opens their sheet, `member_sheet/`.
mod asked;
mod found_members;
mod routes;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json, *},
};

use asked::Search;
use base::common::web::response::Failure;
use found_members::{Answer, Found};
use guild_members::directory::{progression_export, search};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::{query_in, read_answer},
        figures::csv_file::CsvFile,
        forms::{form_choices::Select, htmx_forms::is_from_htmx},
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, texts},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/member_list.html";

const PART: &str = "pages/dashboard/moderation/_member_list_content.html";

const PATH: &str = "/members";

const TEXTS: &[&str] = &[
    "home_no_data",
    "mb_col_activity",
    "mb_col_messages",
    "mb_error_load",
    "mb_no_result",
    "mb_no_result_desc",
    "mb_page_desc",
    "mb_page_title",
    "mb_reset_filters",
    "mb_search_placeholder",
];

/// The columns of the exported file: their text and where the bot puts them.
const EXPORTED: [(&str, &str); 10] = [
    ("mcm_discord_id", "userId"),
    ("home_member", "username"),
    ("lv_level", "level"),
    ("", "xp"),
    ("export_col_currency", "coins"),
    ("export_col_rpg_level", "rpgLevel"),
    ("export_col_rpg_xp", "rpgXp"),
    ("export_col_daily_streak", "dailyStreak"),
    ("export_col_quests", "questsCompleted"),
    ("export_col_rpg_quests", "rpgQuestsCompleted"),
];

/// What `pages/dashboard/moderation/member_list.html` shows.
#[derive(Serialize)]
struct MembersPage {
    query: String,
    selects: Vec<Select>,
    /// The page without any filter.
    address: String,
    is_filtered: bool,
    /// `None` when nothing answers.
    found: Option<Found>,
    export: Export,
    text: Texts,
}

#[derive(Serialize)]
struct Export {
    label: String,
    items: Vec<ExportItem>,
}

#[derive(Serialize)]
struct ExportItem {
    label: &'static str,
    href: String,
    icon: &'static str,
}

pub async fn members(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let search = Search::checked(request.query().unwrap_or_default());
    let path = search.route();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            search::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
        }),
        visit.timezone(&engine),
    );
    let (Some((shell, _)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = MembersPage {
        selects: search.selects(),
        address: link_to(id, PATH),
        is_filtered: !search.is_plain(),
        found: answer.map(|answer| Found::of(answer, &search, id, &zone)),
        export: Export {
            label: text("an_export_button"),
            items: vec![
                ExportItem {
                    label: "CSV",
                    href: link_to(id, PATH) + "/progression.csv",
                    icon: "download",
                },
                ExportItem {
                    label: "JSON",
                    href: format!("/api/dashboard/guilds/{id}/exports/progression"),
                    icon: "download",
                },
            ],
        },
        query: search.text,
        text: texts(TEXTS),
    };
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(
        request,
        template,
        Some(&shell),
        "members",
        &page,
    ))
}

/// `/members/progression.csv`: the level, coins and quests of every member.
pub async fn export_progression(visit: Visit) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Progression {
        members: Vec<serde_json::Map<String, serde_json::Value>>,
    }
    let read = progression_export::read(visit.engine(), visit.member.clone());
    let Some(progression) = read_answer::<Progression>(read).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let titles = EXPORTED.map(|(name, _)| match name {
        "" => "XP".to_string(),
        name => text(name),
    });
    let mut file = CsvFile::with_titles(titles.iter().map(String::as_str));
    for member in &progression.members {
        let cells = EXPORTED.map(|(_, key)| match member.get(key) {
            Some(serde_json::Value::String(text)) => text.clone(),
            Some(serde_json::Value::Null) | None => String::new(),
            Some(value) => value.to_string(),
        });
        file.add(cells.iter().map(String::as_str));
    }
    Ok(file.download("kotbo_progression_membres.csv"))
}
