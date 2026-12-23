//! `GET /drops/history`: the past drops of a server, a page at a time.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    common::{format::iso_date, request::non_empty, response::Failure},
    entities::{drop, rpg_item as item},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

/// The module, and its section.
pub(super) const DROPS: &str = "drops";
const PAGE: usize = 10;
/// What a drop gives (`DROP_TYPES`).
pub(super) const KINDS: [&str; 5] = ["XP", "RPG_XP", "CLAN_POINTS", "COINS", "RPG_ITEM"];

#[derive(Deserialize)]
pub struct Asked {
    #[serde(default, rename = "type", deserialize_with = "non_empty")]
    kind: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    before: Option<String>,
}

/// `GET /drops/history[?type=&before=]`, the latest first. `before` is the
/// date of the last drop shown: a drop published between two pages then never
/// shows twice. A kind or a date that can't be read is ignored.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, DROPS).await?.rights(DROPS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(DROPS));
    }
    let kind = asked.kind.filter(|kind| KINDS.contains(&kind.as_str()));
    let before = asked.before.as_deref().and_then(date);

    let data_id = data_server(db, &member.guild_id).await;
    let (has_more, drops) = page(db, data_id, kind.as_deref(), before).await?;
    Ok(Json(json!({ "hasMore": has_more, "drops": drops })).into_response())
}

/// A page of the drops of the server whose data is `data_id`, the latest
/// first, and whether another follows.
pub(super) async fn page(
    db: &ADb,
    data_id: String,
    kind: Option<&str>,
    before: Option<NaiveDateTime>,
) -> Result<(bool, Vec<Value>), DbErr> {
    let mut drops = drop::Entity::find().filter(drop::Column::GuildId.eq(data_id));
    if let Some(kind) = kind {
        drops = drops.filter(drop::Column::Kind.eq(kind));
    }
    if let Some(before) = before {
        drops = drops.filter(drop::Column::CreatedAt.lt(before));
    }
    // One more than the page, to know whether another follows.
    let mut drops = drops
        .order_by_desc(drop::Column::CreatedAt)
        .limit(PAGE as u64 + 1)
        .all(db)
        .await?;
    let has_more = drops.len() > PAGE;
    drops.truncate(PAGE);

    // A dropped item is told by its name; one deleted since stays `null`.
    let item_ids: HashSet<&str> = drops
        .iter()
        .filter_map(|drop| drop.item_id.as_deref())
        .filter(|id| !id.is_empty())
        .collect();
    let items: Vec<(String, String, String)> = if item_ids.is_empty() {
        Vec::new()
    } else {
        item::Entity::find()
            .select_only()
            .columns([item::Column::Id, item::Column::Name, item::Column::Emoji])
            .filter(item::Column::Id.is_in(item_ids))
            .into_tuple()
            .all(db)
            .await?
    };

    let drops: Vec<Value> = drops
        .iter()
        .map(|drop| {
            let item = drop
                .item_id
                .as_ref()
                .and_then(|id| items.iter().find(|(known, _, _)| known == id))
                .map(|(_, name, emoji)| json!({ "name": name, "emoji": emoji }));
            json!({
                "id": drop.id,
                "type": drop.kind,
                "mode": drop.mode,
                "channelId": drop.channel_id,
                "amount": drop.amount,
                "jackpot": drop.jackpot,
                "maxClaims": drop.max_claims,
                "claimCount": drop.claim_count,
                "item": item,
                "createdAt": iso_date(&drop.created_at),
                "expiresAt": iso_date(&drop.expires_at),
                "closedAt": drop.closed_at.as_ref().map(iso_date),
            })
        })
        .collect();
    Ok((has_more, drops))
}

/// A date as the page sends it back: the one it read on the last drop.
fn date(sent: &str) -> Option<NaiveDateTime> {
    DateTime::parse_from_rfc3339(sent)
        .ok()
        .map(|date| date.naive_utc())
}
