//! `GET /api/public/guilds/{guild_id}/lotteries[/{lottery_id}]`: the open
//! lotteries of a server and the latest drawn, as their public page shows
//! them to anyone.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;

use super::{LOTTERY, stored};
use crate::{
    cache::shared_with_bot,
    common::{
        format::{is_discord_id, iso_date, merged},
        limits::rate_limiter,
        request::VisitorIp,
        response::{Failure, json_error},
    },
    discord::{identities, server},
    entities::{
        economy_config, guild, lottery, lottery_entry as entry, lottery_winner as winner,
        rpg_item as item,
    },
    guild::{features, network::data_server},
};

/// A visitor reads the lotteries 90 times a minute at most.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(90, 60));

const SECONDS_KEPT: u64 = 15;
const KEPT: [(&str, &str); 1] = [("cache-control", "public, max-age=15")];
const MOST_DRAWN: u64 = 20;
const AVATAR_SIZE: u16 = 128;
const USUAL_SERVER_NAME: &str = "Kotbo Server";
const USUAL_CURRENCY: &str = "KotboCoins";

#[derive(Deserialize)]
pub struct LotteryInPath {
    guild_id: String,
    lottery_id: String,
}

/// Letters, digits, `_` and `-`, 64 at most.
fn is_lottery_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'-')
}

fn refused(status: StatusCode, key: &str) -> Response {
    json_error(status, &t(key))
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

fn answered(payload: Value) -> Response {
    (KEPT, Json(payload)).into_response()
}

/// The name and the icon of the server, as Discord tells them.
async fn named(guild_id: &str) -> Value {
    let (name, icon) = match identities::of_server(guild_id, AVATAR_SIZE).await {
        Some((name, icon)) if !name.is_empty() => (name, icon),
        Some((_, icon)) => (USUAL_SERVER_NAME.to_string(), icon),
        None => (USUAL_SERVER_NAME.to_string(), None),
    };
    json!({ "guildName": name, "guildIcon": icon })
}

/// Adds an identifier to those to name, once.
fn note(known: &mut Vec<String>, id: &Value) {
    let new = id
        .as_str()
        .filter(|id| !known.iter().any(|known| known == id));
    if let Some(id) = new {
        known.push(id.to_string());
    }
}

/// Whether the lotteries run on the server.
async fn runs(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let Some(known) = guild::Entity::find_by_id(guild_id.to_string())
        .one(db)
        .await?
    else {
        return Ok(false);
    };
    let (_, running) = features::of_server(db, &known).await?;
    Ok(running.get(LOTTERY) == Some(&true))
}

/// The lotteries `rows` as the public page shows them, with what names their
/// items, their roles and their winners: `{ currency, items, roles }` and the
/// lotteries themselves. Drafts and cancelled ones are left out.
async fn shown(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    rows: &[lottery::Model],
) -> Result<(Value, Vec<Value>), Failure> {
    let rows: Vec<&lottery::Model> = rows
        .iter()
        .filter(|row| row.status == "OPEN" || row.status == "DRAWN")
        .collect();
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).collect();

    let entrants = entry::Entity::find()
        .select_only()
        .column(entry::Column::LotteryId)
        .column_as(entry::Column::Id.count(), "entrants")
        .filter(entry::Column::LotteryId.is_in(ids.iter().copied()))
        .filter(entry::Column::Tickets.gt(0))
        .group_by(entry::Column::LotteryId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let winners = winner::Entity::find()
        .filter(winner::Column::LotteryId.is_in(ids.iter().copied()))
        .order_by_asc(winner::Column::Rank)
        .all(db);
    let currency = economy_config::Entity::find_by_id(data_id.to_string())
        .select_only()
        .columns([
            economy_config::Column::CurrencyName,
            economy_config::Column::CurrencyEmoji,
        ])
        .into_tuple::<(String, String)>()
        .one(db);
    let (entrants, winners, currency) = tokio::try_join!(entrants, winners, currency)?;

    let mut item_ids: Vec<String> = Vec::new();
    let mut role_ids: Vec<String> = Vec::new();
    let mut lotteries: Vec<(Value, Vec<&winner::Model>)> = Vec::with_capacity(rows.len());
    for row in rows {
        let offers = stored::offers(&row.offers);
        let prizes = stored::prizes(&row.prizes);
        for offer in offers.iter().filter(|offer| offer["kind"] == "ITEM") {
            note(&mut item_ids, &offer["itemId"]);
        }
        let required = row.required_role_ids.as_deref().unwrap_or_default();
        for role in required {
            note(&mut role_ids, &json!(role));
        }
        for prize in &prizes {
            match prize["kind"].as_str() {
                Some("ITEM") => note(&mut item_ids, &prize["itemId"]),
                Some("ROLE") => note(&mut role_ids, &prize["roleId"]),
                _ => {}
            }
        }
        let message = match (&row.channel_id, &row.message_id) {
            (Some(channel), Some(message)) if !channel.is_empty() && !message.is_empty() => Some(
                format!("https://discord.com/channels/{guild_id}/{channel}/{message}"),
            ),
            _ => None,
        };
        let entered = entrants
            .iter()
            .find(|(lottery_id, _)| *lottery_id == row.id)
            .map_or(0, |(_, entered)| *entered);
        let lottery = json!({
            "id": row.id,
            "title": row.title,
            "description": row.description,
            "status": row.status,
            "endsAt": iso_date(&row.ends_at),
            "drawnAt": row.drawn_at.as_ref().map(iso_date),
            "ticketCount": row.ticket_count,
            "maxTickets": row.max_tickets,
            "maxTicketsPerMember": row.max_tickets_per_member,
            "participants": entered,
            "requiredRoleIds": required,
            "offers": offers,
            "prizes": prizes,
            "imageUrl": stored::appearance(&row.appearance)["imageUrl"],
            "messageUrl": message,
        });
        let drawn = winners
            .iter()
            .filter(|winner| winner.lottery_id == row.id)
            .collect();
        lotteries.push((lottery, drawn));
    }

    // An item deleted since, or unreadable items, only leave names out.
    let items: Vec<Value> = if item_ids.is_empty() {
        Vec::new()
    } else {
        let whose = Condition::any()
            .add(item::Column::GuildId.is_null())
            .add(item::Column::GuildId.eq(data_id));
        item::Entity::find()
            .select_only()
            .columns([item::Column::Id, item::Column::Name, item::Column::Emoji])
            .filter(item::Column::Id.is_in(item_ids))
            .filter(whose)
            .into_tuple::<(String, String, String)>()
            .all(db)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|(id, name, emoji)| json!({ "id": id, "name": name, "emoji": emoji }))
            .collect()
    };

    // A role Discord doesn't name keeps its identifier.
    let known_server = if role_ids.is_empty() {
        None
    } else {
        server::server(guild_id).await.ok()
    };
    let known_roles = known_server
        .as_deref()
        .and_then(Option::as_ref)
        .map(|server| server.roles.as_slice())
        .unwrap_or_default();
    let roles: Vec<Value> = role_ids
        .iter()
        .map(|id| {
            let name = known_roles
                .iter()
                .find(|role| role.id == *id)
                .map_or(id.as_str(), |role| role.name.as_str());
            json!({ "id": id, "name": name })
        })
        .collect();

    let mut winner_ids: Vec<&str> = Vec::new();
    for (_, drawn) in &lotteries {
        for winner in drawn {
            if !winner_ids.contains(&winner.user_id.as_str()) {
                winner_ids.push(&winner.user_id);
            }
        }
    }
    let known = identities::of_members(db, guild_id, &winner_ids, AVATAR_SIZE).await?;

    let lotteries: Vec<Value> = lotteries
        .into_iter()
        .map(|(lottery, drawn)| {
            let winners: Vec<Value> = drawn
                .into_iter()
                .map(|winner| {
                    let identity = known.get(&winner.user_id);
                    let name = identity.map_or_else(
                        || format!("Utilisateur {}", winner.user_id),
                        |identity| identity.name.clone(),
                    );
                    json!({
                        "rank": winner.rank,
                        "userId": winner.user_id,
                        "prize": stored::prize(&winner.prize),
                        "displayName": name,
                        "avatarUrl": identity.and_then(|identity| identity.avatar_url.as_deref()),
                    })
                })
                .collect();
            merged([lottery, json!({ "winners": winners })])
        })
        .collect();

    let (name, emoji) = currency.unwrap_or_else(|| (USUAL_CURRENCY.to_string(), String::new()));
    let labels = json!({
        "currency": format!("{emoji} {name}").trim(),
        "items": items,
        "roles": roles,
    });
    Ok((labels, lotteries))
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
    let key = format!("guild:{guild_id}:public-lotteries");
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let server = named(&guild_id).await;
    if !runs(db, &guild_id).await? {
        let closed = json!({ "enabled": false, "lotteries": [] });
        return Ok(Json(merged([closed, server])).into_response());
    }
    let data_id = data_server(db, &guild_id).await;
    let of_server =
        || lottery::Entity::find().filter(lottery::Column::GuildId.eq(data_id.as_str()));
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

    let (labels, lotteries) = shown(db, &guild_id, &data_id, &rows).await?;
    let payload = merged([
        json!({ "enabled": true }),
        server,
        labels,
        json!({ "lotteries": lotteries }),
    ]);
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
    if !is_lottery_id(&lottery_id) {
        return Ok(refused(StatusCode::BAD_REQUEST, "api.lottery_id_invalid"));
    }
    if let Err(refusal) = admitted(&guild_id, &visitor) {
        return Ok(refusal);
    }
    let key = format!("guild:{guild_id}:public-lottery:{lottery_id}");
    if let Some(kept) = shared_with_bot::kept(&engine, &key).await {
        return Ok(answered(kept));
    }
    let db = &engine.db;

    let server = named(&guild_id).await;
    if !runs(db, &guild_id).await? {
        let closed = json!({ "enabled": false, "lottery": null });
        return Ok(Json(merged([closed, server])).into_response());
    }
    let data_id = data_server(db, &guild_id).await;
    let row = lottery::Entity::find()
        .filter(lottery::Column::Id.eq(lottery_id.as_str()))
        .filter(lottery::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let rows: Vec<lottery::Model> = row.into_iter().collect();
    let (labels, mut lotteries) = shown(db, &guild_id, &data_id, &rows).await?;
    if lotteries.is_empty() {
        return Ok(refused(
            StatusCode::NOT_FOUND,
            "api.public_lottery_not_found",
        ));
    }

    let payload = merged([
        json!({ "enabled": true }),
        server,
        labels,
        json!({ "lottery": lotteries.swap_remove(0) }),
    ]);
    shared_with_bot::keep(&engine, &key, &payload, SECONDS_KEPT).await;
    Ok(answered(payload))
}
