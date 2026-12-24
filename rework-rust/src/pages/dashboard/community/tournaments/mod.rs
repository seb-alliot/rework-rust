//! `/dashboard/{guild_id}/tournaments`: the staff picks a format, enters the
//! players and says who wins; the bot works out the board. The address holds the
//! tournament (`?t={id}`) with its tab, its phase (`&phase=1`), the match whose
//! result is entered (`&match=0-W-1-0`) or the matches picked by hand
//! (`&layout=1`), and the studio (`?new=1`, `?edit={id}`).
pub(in crate::pages) mod answer;
mod entrants;
mod hand_layout;
pub(in crate::pages) mod labels;
mod list;
mod match_form;
pub(in crate::pages) mod phase_board;
mod results;
pub(in crate::pages) mod sheet;
pub(in crate::pages) mod studio;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use crate::common::response::Failure;
use crate::guild::tournaments::{listing, sheet as guild_sheet};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices,
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{path_with, read_answer},
        translated_texts::{Texts, texts},
    },
};
use crate::settings::SETTINGS;
use answer::{Answer, Detail, Status};
use list::List;
use sheet::{Known, Sheet};
use studio::{FORMAT_TEXTS, Start, Studio};

pub use studio::studio_format;
pub use writes::{
    add, add_entrant, add_player, admit, change, change_entrant, copy, enter_result, lay_out,
    order_entrants, paste_entrants, remove_player, reset_layout, save, schedule, settle_entrant,
    start, undo,
};

const TEMPLATE: &str = "pages/dashboard/community/tournaments.html";
/// What its links and its forms change: alone when htmx asks.
const PART: &str = "pages/dashboard/community/_tournaments_content.html";
const PATH: &str = "/tournaments";
const MODULE: &str = "tournaments";
const LONGEST_ID: usize = 64;

const TEXTS: &[&str] = &[
    "common_close",
    "discord_events_blocked_desc",
    "discord_events_blocked_title",
    "member_search_clear",
    "member_search_left_badge",
    "member_search_loading",
    "member_search_no_results",
    "member_search_prompt",
    "mp_module_off_title",
    "nav_modules",
    "sea_load_error",
    "sea_retry",
    "trn_add_member",
    "trn_add_member_ph",
    "trn_add_name_ph",
    "trn_back",
    "trn_board_empty",
    "trn_board_empty_desc",
    "trn_board_preview",
    "trn_btn_close",
    "trn_btn_new",
    "trn_btn_public",
    "trn_btn_save",
    "trn_btn_start",
    "trn_channel_pick",
    "trn_col_place",
    "trn_description_hint",
    "trn_draw_title",
    "trn_editor_started",
    "trn_empty_desc",
    "trn_empty_title",
    "trn_entrant_drag",
    "trn_entrant_rename",
    "trn_entrant_replace_ph",
    "trn_entrants_empty",
    "trn_entrants_empty_desc",
    "trn_entrants_order_hint",
    "trn_error_title_required",
    "trn_field_channel",
    "trn_field_description",
    "trn_field_max_entrants",
    "trn_field_result_roles",
    "trn_field_roles",
    "trn_field_scheduled_at",
    "trn_field_team",
    "trn_field_team_size",
    "trn_field_title",
    "trn_field_vote_duration",
    "trn_field_votes_at_once",
    "trn_field_winner",
    "trn_history_empty",
    "trn_history_empty_desc",
    "trn_history_failed",
    "trn_history_undo",
    "trn_layout_btn",
    "trn_layout_group_alone",
    "trn_layout_missing",
    "trn_layout_pair_full",
    "trn_layout_reset",
    "trn_layout_title",
    "trn_list_heading",
    "trn_max_entrants_hint",
    "trn_page_desc",
    "trn_page_title",
    "trn_paste_btn",
    "trn_paste_duplicates",
    "trn_paste_hint",
    "trn_paste_label",
    "trn_paste_submit",
    "trn_paste_title",
    "trn_play_empty",
    "trn_play_empty_desc",
    "trn_play_rank",
    "trn_play_recent",
    "trn_result_clear",
    "trn_result_places_invalid",
    "trn_result_roles_hint",
    "trn_result_roles_ph",
    "trn_roles_hint",
    "trn_roles_ph",
    "trn_schedule_place",
    "trn_schedule_place_ph",
    "trn_schedule_save",
    "trn_schedule_time",
    "trn_scheduled_at_hint",
    "trn_standings_running",
    "trn_start_desc",
    "trn_start_live",
    "trn_start_live_hint",
    "trn_start_live_layout",
    "trn_start_order",
    "trn_start_order_hint",
    "trn_start_random",
    "trn_start_random_hint",
    "trn_start_title",
    "trn_studio_cancel",
    "trn_studio_details",
    "trn_tabs_label",
    "trn_team_captain",
    "trn_team_code",
    "trn_team_solo",
    "trn_team_solo_hint",
    "trn_team_teams",
    "trn_team_teams_hint",
    "trn_title_ph",
    "trn_winner_staff",
    "trn_winner_staff_hint",
    "trn_winner_votes",
    "trn_winner_votes_hint",
];

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Tab {
    #[default]
    Board,
    /// While it runs.
    Play,
    Entrants,
    Standings,
    /// For who enters the results.
    History,
}

impl Tab {
    /// As the address names it.
    fn id(self) -> &'static str {
        match self {
            Self::Board => "board",
            Self::Play => "play",
            Self::Entrants => "entrants",
            Self::Standings => "standings",
            Self::History => "history",
        }
    }
}

#[derive(Default, Deserialize)]
pub struct Asked {
    /// The tournament opened.
    t: Option<String>,
    #[serde(default)]
    tab: Tab,
    #[serde(default)]
    phase: usize,
    /// `phase-stage-round-position`.
    #[serde(rename = "match")]
    played: Option<String>,
    layout: Option<String>,
    new: Option<String>,
    edit: Option<String>,
}

/// What `pages/dashboard/community/tournaments.html` shows.
#[derive(Serialize)]
struct TournamentsPage {
    is_off: bool,
    modules: String,
    address: String,
    may_manage: bool,
    content: Content,
    text: Texts,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Content {
    List(List),
    Sheet(Box<Sheet>),
    Studio(Box<Studio>),
}

/// Whether it may be the id of a tournament.
fn is_id(id: &str) -> bool {
    (1..=LONGEST_ID).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// A tournament, with its entrants and its board.
async fn detail_of(visit: &Visit, id: &str) -> Option<Detail> {
    read_answer(async {
        let id = path_with("tournament_id", id)?;
        let sheet = guild_sheet::read(visit.engine(), visit.member.clone(), id);
        Ok::<_, Failure>(sheet.await)
    })
    .await
}

pub async fn tournaments(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// The page as `asked`, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    // The bot refuses the others, whatever they may do with the module.
    let may_manage = visit.member.access.can_manage_settings();
    let edited = asked.edit.as_deref().filter(|_| may_manage);
    let opened = edited.or(asked.t.as_deref()).filter(|id| is_id(id));
    let detail = async { detail_of(visit, opened?).await };
    let (shell, answer, detail, channels, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(listing::read(visit.engine(), visit.member.clone())),
        detail,
        form_choices::writable_channels(visit),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let address = link_to(visit.guild_id(), PATH);
    let channels = channels.unwrap_or_default();
    let is_edited =
        |detail: &Detail| edited.is_some() && detail.tournament.status != Status::Cancelled;
    let edited_detail = detail.as_ref().filter(|detail| is_edited(detail));
    let is_new = may_manage && edited.is_none() && asked.new.is_some();
    let content = if is_new || edited_detail.is_some() {
        Content::Studio(Box::new(Studio::of(Start {
            saved: edited_detail,
            channels,
            roles: form_choices::roles(visit).await.unwrap_or_default(),
            address: &address,
            zone,
        })))
    } else if let Some(detail) = &detail {
        let known = Known {
            detail,
            interested: answer.as_ref().and_then(|answer| {
                let listed = answer
                    .tournaments
                    .iter()
                    .find(|listed| listed.tournament.id == detail.tournament.id);
                listed?.interested
            }),
            channels: &channels,
            may_manage,
            address: &address,
            guild_id: visit.guild_id(),
            zone,
        };
        Content::Sheet(Box::new(known.sheet(&asked, visit).await))
    } else {
        Content::List(List::of(answer, &address, &zone))
    };
    let mut text = texts(TEXTS);
    text.extend(texts(FORMAT_TEXTS));
    let page = TournamentsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(visit.guild_id(), "/modules"),
        address,
        may_manage,
        content,
        text,
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "tournaments", &page))
}

/// The same tournament, for whoever has the link.
fn public_address(guild_id: &str, id: &str) -> String {
    format!("{}/{guild_id}/brackets/{id}", SETTINGS.dashboard_url)
}
