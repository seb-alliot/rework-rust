//! `/giveaways/{giveaway_id}/participants`: who entered a draw, and those the staff takes
//! out of it.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};

use super::{Doing, DrawInPath, enter, missing, named, refreshing::rewrite, refused};
use crate::{
    listing::{PICTURE, Profile, profiles},
    note, settings,
};
use base_bot::told::after_write::tell_site;
use base_database::db::now;
use base_discord_people::{identities::once_each, present_members::known_members};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use guild_core::access::{InGuild, Own};

/// What the website of the server shows of the draws.
const SITE_BLOCK: &str = "module:giveaways";

#[derive(Serialize)]
pub struct EntrantsAnswer<'a> {
    pub participants: Vec<Profile<'a>>,
    /// Kept out of every draw of the server.
    pub blocked: Vec<Profile<'a>>,
}

/// `GET /giveaways/{giveaway_id}/participants`, the first to enter first.
pub async fn list(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(DrawInPath { giveaway_id }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member, Doing::Reading).await?;
    let entered = search!(Entity => Id eq giveaway_id, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Participants)
        .into_tuple::<Option<Vec<String>>>()
        .one(db)
        .await?;
    let entered = entered.ok_or_else(missing)?.unwrap_or_default();
    let in_force = settings::in_force(&engine, guild_id).await?;
    let blocked = in_force.shown(guild_id).blocked_user_ids;

    let user_ids = once_each(entered.iter().chain(blocked).map(String::as_str));
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
    let answer = EntrantsAnswer {
        participants: profiles(&entered, &known),
        blocked: profiles(blocked, &known),
    };
    Ok(Json(answer).into_response())
}

/// The prize of the draw and who entered it, for the button that lists them. `None` for a
/// draw that is gone, and where the server no longer offers the list: the button of an old
/// announcement is still there.
pub async fn shown_to_members(
    engine: &AEngine,
    guild_id: &str,
    giveaway_id: &str,
) -> Result<Option<(String, Vec<String>)>, DbErr> {
    let in_force = settings::in_force(engine, guild_id).await?;
    if !in_force.shown(guild_id).show_participants_button {
        return Ok(None);
    }
    let draw = named(&engine.db, guild_id, giveaway_id).await?;
    Ok(draw.map(|draw| (draw.prize, draw.participants.unwrap_or_default())))
}

#[derive(Deserialize)]
pub struct EntrantInPath {
    giveaway_id: String,
    user_id: String,
}

/// `DELETE /giveaways/{giveaway_id}/participants/{user_id}`: the member may enter again
/// while the draw is open.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(EntrantInPath {
        giveaway_id,
        user_id,
    }): Path<EntrantInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::RemovingFromDraws).await?;
    let Some(draw) = take_out_of(db, &data_id, &giveaway_id, &user_id).await? else {
        return Err(refused(StatusCode::NOT_FOUND, "api.giveaway_not_entered"));
    };

    let details = format!("Membre {user_id}, giveaway {giveaway_id}");
    note(db, &member, "Participant retiré d'un giveaway", &details).await;
    tell_of(&engine, &member.guild_id, vec![draw]);
    Ok(Json(json!({ "success": true })).into_response())
}

/// The draw without the member; `None` when they aren't in it.
async fn take_out_of(
    db: &ADb,
    data_id: &str,
    giveaway_id: &str,
    user_id: &str,
) -> Result<Option<Model>, DbErr> {
    let transaction = db.begin().await?;
    // Held as the bot holds it for a click on its button: neither undoes the other.
    let held = search!(Entity => Id eq giveaway_id, GuildId eq data_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(held) = held else {
        return Ok(None);
    };
    let left = without(&transaction, held, user_id).await?;
    transaction.commit().await?;
    Ok(left)
}

/// Takes the member out of `held`, and out of the winners the staff has yet to accept.
/// Those already paid stay: their prize is gone. `None` when they weren't in it.
pub(super) async fn without(
    transaction: &DatabaseTransaction,
    mut held: Model,
    user_id: &str,
) -> Result<Option<Model>, DbErr> {
    let is_in = |user_ids: &Option<Vec<String>>| user_ids.iter().flatten().any(|id| id == user_id);
    if !is_in(&held.participants) && !is_in(&held.pending_winners) {
        return Ok(None);
    }
    for user_ids in [&mut held.participants, &mut held.pending_winners] {
        user_ids.get_or_insert_default().retain(|id| id != user_id);
    }
    let left = ActiveModel {
        participants: Set(held.participants.clone()),
        pending_winners: Set(held.pending_winners.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(left)
        .filter(Column::Id.eq(held.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(Some(held))
}

/// Tells the website, and writes the announcements still open again: they say how many
/// take part.
pub(super) fn tell_of(engine: &AEngine, guild_id: &str, mut changed: Vec<Model>) {
    if changed.is_empty() {
        return;
    }
    tell_site(guild_id, SITE_BLOCK);
    changed.retain(|draw| !draw.ended && draw.message_id.is_some());
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    run_in_background("annonces des giveaways en cours", async move {
        rewrite(&engine, &guild_id, &changed).await
    });
}
