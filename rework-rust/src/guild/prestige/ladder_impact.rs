//! `POST /ranked/ladder/impact`: how the members would spread over a ladder
//! before it is saved.
use runique::prelude::serde_json::{Value, json};
use runique::{axum::body::Bytes, prelude::*};

use super::{Doing, enter, ladder};
use base_cache as cache;
use base_web::response::Failure;
use base_writing::sent_values::is_truthy;
use entities_progression::ranked_member::{Column, Entity};
use guild_core::{access::Own, network::data_server};

/// `POST /ranked/ladder/impact`: `{ ladder? }` or `{ curve? }`; without either,
/// the ladder in force. Counted by the database, tier by tier.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    body: Bytes,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // Read whatever the content type, as the bot does; nothing sent is `{}`.
    let sent: Value = if body.trim_ascii().is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body)?
    };

    let sent_ladder = sent.get("ladder").filter(|ladder| is_truthy(ladder));
    let sent_curve = sent.get("curve").filter(|curve| is_truthy(curve));
    let tiers = match (sent_ladder, sent_curve) {
        (Some(sent), _) => ladder::normalised(Some(sent)),
        (None, Some(curve)) => ladder::generated(Some(curve)),
        (None, None) => ladder::in_force(cache::ranked::settings(db, &data_id).await?.as_ref()),
    };

    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id.as_str()));
    let total = of_server().count(db).await?;
    let mut changed = 0;
    let mut distribution = Vec::with_capacity(tiers.len());
    for (index, tier) in tiers.iter().enumerate() {
        let mut within = of_server();
        if index > 0 {
            within = within.filter(Column::Rp.gte(tier.min_rp));
        }
        if let Some(next) = tiers.get(index + 1) {
            within = within.filter(Column::Rp.lt(next.min_rp));
        }
        let moving = within.clone().filter(Column::TierKey.ne(tier.key.as_str()));
        let (counted, moved) = tokio::try_join!(within.count(db), moving.count(db))?;
        changed += moved;
        distribution.push(counted);
    }

    let tiers: Vec<Value> = tiers.iter().map(ladder::Tier::shown).collect();
    Ok(Json(json!({
        "ladder": tiers,
        "total": total,
        "changed": changed,
        "distribution": distribution,
    }))
    .into_response())
}
