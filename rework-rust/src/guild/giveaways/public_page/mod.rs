//! `GET /api/public/guilds/{guild_id}/giveaways[/{giveaway_id}]`: the draws of a
//! server as their public page shows them to anyone: how many take part, never
//! who.
mod shown_draws;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::GIVEAWAYS;
use base_cache::shared_with_bot;
use base_discord::server_content::server;
use base_web::{limits::rate_limiter, request::VisitorIp, response::Failure};
use base_writing::format::{is_discord_id, is_public_id};
use entities_community_life::giveaway::{Column, Entity, Model};
use guild_core::{
    network::data_server,
    public_page::{ShownServer, admit, key_in_language, runs, shown_server},
};
use shown_draws::{PublicDraw, ShownDraws};

/// A visitor reads the draws 90 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(90, 60));

/// Short: the clock and the count move all the time, but a page many people open
/// doesn't read the database for each.
const SECONDS_KEPT: u64 = 15;
const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=15")];

/// The closed draws still listed. The open ones all are.
const MOST_ENDED: u64 = 30;

#[derive(Deserialize)]
pub struct DrawInPath {
    guild_id: String,
    giveaway_id: String,
}

#[derive(Serialize)]
struct DrawsAnswer<'a> {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
    giveaways: Vec<PublicDraw<'a>>,
}

#[derive(Serialize)]
struct DrawAnswer<'a> {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
    giveaway: Option<NamedDraw<'a>>,
}

/// A draw, with the name of its channel.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NamedDraw<'a> {
    #[serde(flatten)]
    draw: PublicDraw<'a>,
    channel_name: Option<String>,
}

fn answered(payload: impl Serialize) -> Response {
    (KEPT, Json(payload)).into_response()
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// The open draws, the first to end first, then the latest closed.
async fn listed(db: &ADb, data_id: &str) -> Result<Vec<Model>, DbErr> {
    let of_server =
        |ended: bool| search!(Entity => GuildId eq data_id, Ended eq ended).into_select();
    let open = of_server(false).order_by_asc(Column::EndsAt).all(db);
    let ended = of_server(true)
        .order_by_desc(Column::EndsAt)
        .limit(MOST_ENDED)
        .all(db);
    let (mut rows, ended) = tokio::try_join!(open, ended)?;
    rows.extend(ended);
    Ok(rows)
}

/// `GET /api/public/guilds/{guild_id}/giveaways`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(guild_id): Path<String>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.guild_id_invalid"));
    }
    admit(&READS, &visitor, "api.too_many_requests_later")?;
    let key = key_in_language(format!("guild:{guild_id}:public-giveaways"));
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let (server, runs) = tokio::join!(shown_server(&guild_id), runs(db, &guild_id, GIVEAWAYS));
    // Left visible, the draws would take players the bot no longer draws from.
    if !runs? {
        let closed = DrawsAnswer {
            enabled: false,
            server,
            giveaways: Vec::new(),
        };
        return Ok(Json(closed).into_response());
    }
    let data_id = data_server(db, &guild_id).await;
    let rows = listed(db, &data_id).await?;
    let shown = ShownDraws::of(db, &guild_id, &data_id, rows).await?;
    let payload = DrawsAnswer {
        enabled: true,
        server,
        giveaways: shown.draws(&guild_id).collect(),
    };
    shared_with_bot::keep(&engine, &key, &payload, SECONDS_KEPT).await;
    Ok(answered(payload))
}

/// The name of the channel of a draw, `None` when Discord doesn't tell it.
async fn channel_name(guild_id: &str, channel_id: &str) -> Option<String> {
    let known = server::server(guild_id).await.ok()?;
    let channel = (*known).as_ref()?.channel(channel_id)?;
    Some(channel.name.clone())
}

/// `GET /api/public/guilds/{guild_id}/giveaways/{giveaway_id}`: one draw.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(DrawInPath {
        guild_id,
        giveaway_id,
    }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.guild_id_invalid"));
    }
    if !is_public_id(&giveaway_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.giveaway_id_invalid"));
    }
    admit(&READS, &visitor, "api.too_many_requests_later")?;
    let key = key_in_language(format!("guild:{guild_id}:public-giveaway:{giveaway_id}"));
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let (server, runs) = tokio::join!(shown_server(&guild_id), runs(db, &guild_id, GIVEAWAYS));
    if !runs? {
        let closed = DrawAnswer {
            enabled: false,
            server,
            giveaway: None,
        };
        return Ok(Json(closed).into_response());
    }
    // The server's filter keeps a draw from being read from another server's
    // address.
    let data_id = data_server(db, &guild_id).await;
    let row = search!(Entity => Id eq giveaway_id.as_str(), GuildId eq data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.public_giveaway_not_found"))?;
    let channel_name = channel_name(&guild_id, &row.channel_id).await;
    let shown = ShownDraws::of(db, &guild_id, &data_id, vec![row]).await?;
    let giveaway = shown
        .draws(&guild_id)
        .next()
        .map(|draw| NamedDraw { draw, channel_name });
    let payload = DrawAnswer {
        enabled: true,
        server,
        giveaway,
    };
    shared_with_bot::keep(&engine, &key, &payload, SECONDS_KEPT).await;
    Ok(answered(payload))
}
