//! `GET /api/public/guilds/{guild_id}/ranked`: the first members of the ranking
//! and the ladder they climb, as its public page shows them to anyone.
use runique::prelude::*;

use super::{
    ladder::Tier,
    leaderboard::{Named, PICTURE, RankedLine, best},
};
use base_database::ranked_settings;
use base_discord_people::identities;
use base_web::{request::GuildInPath, response::Failure};
use entities_progression::ranked_config;
use guild_core::{
    network::data_server_of,
    public_page::{ShownServer, USUAL_SERVER_NAME, known_id, shown_server},
};

const MOST_SHOWN: u64 = 100;

#[derive(Serialize)]
struct PublicRanking<'a> {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
    ladder: &'a [Tier],
    entries: Vec<Named<'a, RankedLine<'a>>>,
}

/// What a server without the ranking answers: the link may have been shared before.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClosedRanking {
    enabled: bool,
    entries: [(); 0],
    guild_name: &'static str,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    let db = &engine.db;
    let data_id = data_server_of(db, &guild_id, ranked_config::Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    if !settings.is_some_and(|settings| settings.enabled) {
        let closed = ClosedRanking {
            enabled: false,
            entries: [],
            guild_name: USUAL_SERVER_NAME,
        };
        return Ok(Json(closed).into_response());
    }

    let best = best(db, &data_id, 0, MOST_SHOWN).await?;
    let user_ids: Vec<&str> = best.user_ids().collect();
    let (server, known) = tokio::join!(
        shown_server(&guild_id),
        identities::of_members(db, &guild_id, &user_ids, PICTURE),
    );
    // Without the names when they can't be read.
    let known = known.unwrap_or_default();
    Ok(Json(PublicRanking {
        enabled: true,
        server,
        ladder: best.ladder(),
        entries: best.lines(&known),
    })
    .into_response())
}
