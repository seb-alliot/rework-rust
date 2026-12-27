//! `/dashboard/{guild_id}/members`: the server's members, searched and sorted by
//! the bot. Each opens their sheet, `member_sheet/`.
mod asked;
mod bulk_role;
mod comparison;
mod filters;
mod found_members;
mod routes;
mod suggestions;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json, *},
};

use asked::Search;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use found_members::{Answer, Found};
use guild_members::directory::{progression_export, search};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::csv_file::CsvFile,
    forms::{
        form_choices::{Choice, Select},
        htmx_forms::is_from_htmx,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/moderation/member_list.html";

const PART: &str = "pages/dashboard/moderation/_member_list_content.html";

const PATH: &str = "/members";

const TEXTS: &[&str] = &[
    "common_close",
    "mb_bulk_add",
    "mb_bulk_confirm_add",
    "mb_bulk_confirm_desc",
    "mb_bulk_confirm_remove",
    "mb_bulk_remove",
    "mb_bulk_role_ph",
    "mb_cmp_action",
    "mb_cmp_loading",
    "mb_cmp_need_two",
    "mb_cmp_title",
    "mb_col_activity",
    "mb_col_messages",
    "mb_copy_view_link",
    "mb_error_load",
    "mb_markers_label",
    "mb_no_result",
    "mb_no_result_desc",
    "mb_page_desc",
    "mb_page_title",
    "mb_reset_filters",
    "mb_search_placeholder",
    "mb_select_clear",
    "mb_select_done",
    "mb_select_hint",
    "mb_select_mode",
    "mb_select_page",
    "mb_selected",
    "mb_selected_one",
    "mb_view_link_copied",
];

/// As many as the bot changes the roles of at once.
const MOST_PICKED: usize = 50;

/// The columns of the file of the members picked.
const PICKED_COLUMNS: [&str; 6] = [
    "mcm_discord_id",
    "home_member",
    "mb_col_name",
    "mb_sort_joined",
    "mb_col_activity",
    "mb_col_messages",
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
    /// The page with the filters it has, to share.
    view: String,
    /// `None` when nothing answers.
    found: Option<Found>,
    /// Where other filters to try are asked for, when nobody is found.
    suggestions: String,
    export: Export,
    /// The roles to give to those picked, for who moderates the members.
    roles: Vec<Choice>,
    may_change_roles: bool,
    most_picked: usize,
    too_many_picked: String,
    picked_columns: Vec<String>,
    text: &'static Texts,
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
    let (shell, answer, zone, roles) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<Answer>(async {
            search::read(visit.engine(), visit.member.clone(), query_in(&path)?).await
        }),
        visit.timezone(&engine),
        server_choices::roles(&visit),
    );
    let (Some((shell, state)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = MembersPage {
        selects: search.selects(roles.as_deref().unwrap_or_default()),
        view: search.address(id),
        suggestions: format!("{}/suggestions?{}", link_to(id, PATH), search.query()),
        roles: roles.unwrap_or_default(),
        may_change_roles: state.may_settle("members", visit.member.access),
        too_many_picked: text_with("mb_select_limit", &[("count", &MOST_PICKED.to_string())]),
        most_picked: MOST_PICKED,
        picked_columns: PICKED_COLUMNS.map(text).to_vec(),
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
        text: kept_texts(TEXTS),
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
