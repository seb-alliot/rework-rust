//! `GET /giveaways`: every draw of the server, with the names of who started
//! them and of who won.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, enter, manages_draws};
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::people::{
        identities::once_each,
        present_members::{Known, known_members},
    },
};
use entities_community_life::giveaway::{Column, Entity};
use guild_core::access::InGuild;

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// Who `user_id` is, by their identifier for someone unknown.
fn profile(user_id: &str, known: &HashMap<String, Known>) -> Value {
    let who = known.get(user_id);
    let name = who.and_then(Known::shown_name);
    json!({
        "userId": user_id,
        "username": who.and_then(Known::account_name),
        "displayName": name.map_or_else(|| format!("Utilisateur {user_id}"), str::to_string),
        "avatarUrl": who.and_then(Known::picture).filter(|picture| !picture.is_empty()),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanManageAnswer {
    pub can_manage: bool,
    pub giveaways: Vec<Value>,
}

/// `GET /giveaways`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let draws = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    let user_ids = once_each(draws.iter().flat_map(|draw| {
        let winners = draw.winners.iter().chain(&draw.pending_winners).flatten();
        winners.chain(&draw.created_by_id).map(String::as_str)
    }));
    // The roles that run the draws open the buttons: the page must know.
    let may_run = async {
        member.access.can_manage_settings() || manages_draws(db, &member).await.unwrap_or(false)
    };
    let (known, may_run) = tokio::join!(
        known_members(db, &member.guild_id, &user_ids, PICTURE),
        may_run
    );
    let known = known?;

    let profiles = |user_ids: &Option<Vec<String>>| -> Vec<Value> {
        let user_ids = user_ids.iter().flatten();
        user_ids.map(|user_id| profile(user_id, &known)).collect()
    };
    let draws: Vec<Value> = draws
        .iter()
        .map(|draw| {
            let creator = draw.created_by_id.as_deref().filter(|id| !id.is_empty());
            let mut line = whole_row(draw);
            line["creatorProfile"] = json!(creator.map(|id| profile(id, &known)));
            line["winnerProfiles"] = json!(profiles(&draw.winners));
            line["pendingWinnerProfiles"] = json!(profiles(&draw.pending_winners));
            line
        })
        .collect();
    Ok(Json(CanManageAnswer {
        can_manage: may_run,
        giveaways: draws,
    })
    .into_response())
}
