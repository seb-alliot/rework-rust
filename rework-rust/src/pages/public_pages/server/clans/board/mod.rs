//! `/{guild_id}/clan-rpg`: the clans, their raid and their quests on one page,
//! with whatever of the two the server has on.
mod page_content;

use runique::{axum::extract::Request, prelude::*};

use super::{
    Asked,
    answer::{clans, find_clan_or_member, rpg},
};
use crate::server::{GuildInPath, open_public_page, rendered};
use page_content::BoardPage;

const TEMPLATE: &str = "pages/public_server/clan_board.html";

const OLD_AS: &str = "clans-rpg";

const RAID: &str = "raid";

const RANKING: &str = "ranking";

const BETS: &str = "bets";

const DEBTS: &str = "debts";

const SOLO: &str = "solo";

const OWN_TEXTS: &[&str] = &[
    "clan_board_fold_members",
    "clan_board_fold_no_debt",
    "clan_board_quest_detail",
    "clan_board_raid_no_team",
    "clan_board_raid_strikers",
    "clan_public_tab_debts",
    "rpg_public_clans_title",
    "rpg_public_raid_bar",
];

pub async fn board(
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<Asked>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match open_public_page(&engine, &guild_id, Some(OLD_AS), request).await {
        Ok(request) => request,
        Err(answer) => return answer,
    };
    let (parts, body) = request.into_parts();
    let (war, adventures, found) = tokio::join!(
        clans(&parts, &guild_id),
        rpg(&parts, &guild_id),
        find_clan_or_member(&parts, &guild_id, &asked)
    );
    let page = BoardPage::of(guild_id, war, adventures, found.as_ref(), &asked);
    let request = Request::from_parts(parts, body);
    rendered(request, TEMPLATE, "board", &page).await
}
