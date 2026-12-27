//! `/{guild_id}/leveling/classement[/{user_id}]`: the levels of the members, one
//! of them put forward. The bot gives this ranking to the browsers only: the
//! script reads it at `/api/public/guilds/{guild_id}/leveling`.
use runique::{axum::extract::Request, prelude::*};

use super::{FRAME_TEXTS, USUAL_SERVER_NAME, open_public_page, rendered};
use base_writing::format::is_discord_id;
use tools::writing::{
    kept_texts::{kept_lists, kept_texts},
    translated_texts::{Texts, text_with},
};

const TEMPLATE: &str = "pages/public_server/leveling.html";
const OLD_AS: &str = "leaderboard-xp";

const TEXTS: &[&str] = &[
    "leveling_public_clear_filter",
    "leveling_public_clear_search",
    "leveling_public_col_level",
    "leveling_public_col_member",
    "leveling_public_col_progress",
    "leveling_public_col_rank",
    "leveling_public_col_xp",
    "leveling_public_disabled_desc",
    "leveling_public_disabled_title",
    "leveling_public_error_loading",
    "leveling_public_error_title",
    "leveling_public_header_subtitle",
    "leveling_public_leaderboard_empty",
    "leveling_public_members_title",
    "leveling_public_search_placeholder",
    "leveling_public_stat_avg_level",
    "leveling_public_stat_max_level",
    "leveling_public_stat_members",
    "leveling_public_stat_total_xp",
    "leveling_public_top_trio",
    "leveling_public_total_xp_label",
    "lpx_share",
];
/// What the script says.
const SAID: &[&str] = &[
    "leveling_public_leaderboard_empty",
    "leveling_public_level_n",
    "leveling_public_no_member_found",
    "leveling_public_page_title",
    "leveling_public_rank_1",
    "leveling_public_rank_2",
    "leveling_public_rank_3",
    "leveling_public_unknown_member",
    "lpx_copied",
    "lpx_gap",
    "lpx_leading",
    "lpx_share",
];

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
    #[serde(default)]
    user_id: Option<String>,
}

/// The older links name the member after the `?`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default)]
    user: Option<String>,
    #[serde(default)]
    user_id: Option<String>,
}

/// What `pages/public_server/leveling.html` shows.
#[derive(Serialize)]
struct LevelingPage {
    guild_id: String,
    /// The member put forward.
    user_id: String,
    title: String,
    description: String,
    said: &'static Texts,
    text: &'static Texts,
}

pub async fn leveling(
    Path(InPath { guild_id, user_id }): Path<InPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    if user_id.as_deref().is_some_and(|id| !is_discord_id(id)) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let request = match open_public_page(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let named = [("guildName", USUAL_SERVER_NAME)];
    let page = LevelingPage {
        user_id: user_id
            .or(asked.user)
            .or(asked.user_id)
            .filter(|id| is_discord_id(id))
            .unwrap_or_default(),
        guild_id,
        title: text_with("leveling_public_page_title", &named),
        description: text_with("leveling_public_meta_desc", &named),
        said: kept_texts(SAID),
        text: kept_lists(&[TEXTS, FRAME_TEXTS]),
    };
    rendered(request, TEMPLATE, "leveling", &page).await
}
