//! `GET /api/public/guilds/{guild_id}/lotteries[/{lottery_id}]`: the open
//! lotteries of a server and the latest drawn, as their public page shows
//! them to anyone.
mod shown_lotteries;

use runique::{
    prelude::*,
    translation::{current_lang, t},
};

use base_cache::shared_with_bot;
use base_web::{
    limits::rate_limiter,
    request::VisitorIp,
    response::{Failure, json_error},
};
use base_writing::format::{is_discord_id, is_public_id};
use entities_games::lottery;
use guild_core::network::data_server;
use shown_lotteries::{Labels, NamedServer, PublicLottery, ShownLotteries, named, runs};

/// A visitor reads the lotteries 90 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(90, 60));

const SECONDS_KEPT: u64 = 15;

const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=15")];

const MOST_DRAWN: u64 = 20;

#[derive(Deserialize)]
pub struct LotteryInPath {
    guild_id: String,
    lottery_id: String,
}

fn refused(status: StatusCode, key: &str) -> Response {
    json_error(status, &t(key))
}

#[derive(Serialize)]
pub struct LotteriesAnswer<'a> {
    pub enabled: bool,
    #[serde(flatten)]
    pub server: NamedServer,
    /// Left out where the lotteries don't run.
    #[serde(flatten)]
    pub labels: Option<Labels<'a>>,
    pub lotteries: Vec<PublicLottery<'a>>,
}

#[derive(Serialize)]
pub struct LotteryAnswer<'a> {
    pub enabled: bool,
    #[serde(flatten)]
    pub server: NamedServer,
    #[serde(flatten)]
    pub labels: Option<Labels<'a>>,
    pub lottery: Option<PublicLottery<'a>>,
}

/// Refuses what isn't a server's identifier and a visitor who asks too often.
fn admitted(guild_id: &str, visitor: &VisitorIp) -> Result<(), Response> {
    if !is_discord_id(guild_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.guild_id_invalid"));
    }
    if !READS.is_allowed(&visitor.key()) {
        return Err(refused(
            StatusCode::TOO_MANY_REQUESTS,
            "api.too_many_requests_later",
        ));
    }
    Ok(())
}

/// Where an answer is kept for the visitor's language, in which a winner nobody
/// knows is named. The bot's own `key` holds its French.
fn in_language(key: String) -> String {
    match current_lang().code() {
        "fr" => key,
        language => format!("{key}:{language}"),
    }
}

fn answered(payload: impl Serialize) -> Response {
    (KEPT, Json(payload)).into_response()
}

/// `GET /api/public/guilds/{guild_id}/lotteries`: the open ones, the first to
/// end first, then the latest drawn.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(guild_id): Path<String>,
) -> Result<Response, Failure> {
    if let Err(refusal) = admitted(&guild_id, &visitor) {
        return Ok(refusal);
    }
    let key = in_language(format!("guild:{guild_id}:public-lotteries"));
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let (server, runs) = tokio::join!(named(&guild_id), runs(db, &guild_id));
    if !runs? {
        let closed = LotteriesAnswer {
            enabled: false,
            server,
            labels: None,
            lotteries: Vec::new(),
        };
        return Ok(Json(closed).into_response());
    }
    let data_id = data_server(db, &guild_id).await;
    let of_server = || search!(lottery::Entity => GuildId eq data_id.as_str());
    let open = of_server()
        .filter(lottery::Column::Status.eq("OPEN"))
        .order_by_asc(lottery::Column::EndsAt)
        .all(db);
    let drawn = of_server()
        .filter(lottery::Column::Status.eq("DRAWN"))
        .order_by_desc(lottery::Column::DrawnAt)
        .limit(MOST_DRAWN)
        .all(db);
    let (mut rows, drawn) = tokio::try_join!(open, drawn)?;
    rows.extend(drawn);

    let shown = ShownLotteries::of(db, &guild_id, &data_id, rows).await?;
    let payload = LotteriesAnswer {
        enabled: true,
        server,
        labels: Some(shown.labels()),
        lotteries: shown.lotteries(&guild_id),
    };
    shared_with_bot::keep(&engine, &key, &payload, SECONDS_KEPT).await;
    Ok(answered(payload))
}

/// `GET /api/public/guilds/{guild_id}/lotteries/{lottery_id}`: one lottery,
/// open or drawn.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    Path(LotteryInPath {
        guild_id,
        lottery_id,
    }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    if !is_discord_id(&guild_id) {
        return Ok(refused(StatusCode::BAD_REQUEST, "api.guild_id_invalid"));
    }
    if !is_public_id(&lottery_id) {
        return Ok(refused(StatusCode::BAD_REQUEST, "api.lottery_id_invalid"));
    }
    if let Err(refusal) = admitted(&guild_id, &visitor) {
        return Ok(refusal);
    }
    let key = in_language(format!("guild:{guild_id}:public-lottery:{lottery_id}"));
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let (server, runs) = tokio::join!(named(&guild_id), runs(db, &guild_id));
    if !runs? {
        let closed = LotteryAnswer {
            enabled: false,
            server,
            labels: None,
            lottery: None,
        };
        return Ok(Json(closed).into_response());
    }
    let data_id = data_server(db, &guild_id).await;
    let row = search!(lottery::Entity =>
        Id eq lottery_id.as_str(), GuildId eq data_id.as_str())
    .first(db)
    .await?;
    let rows: Vec<lottery::Model> = row.into_iter().collect();
    let shown = ShownLotteries::of(db, &guild_id, &data_id, rows).await?;
    let lottery = shown.lotteries(&guild_id).into_iter().next();
    if lottery.is_none() {
        return Ok(refused(
            StatusCode::NOT_FOUND,
            "api.public_lottery_not_found",
        ));
    }

    let payload = LotteryAnswer {
        enabled: true,
        server,
        labels: Some(shown.labels()),
        lottery,
    };
    shared_with_bot::keep(&engine, &key, &payload, SECONDS_KEPT).await;
    Ok(answered(payload))
}
