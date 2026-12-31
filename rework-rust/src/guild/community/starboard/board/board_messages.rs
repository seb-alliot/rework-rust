//! `POST /starboard/entries/{entry_id}/{deed}`: a message the staff takes off the
//! starboard for good (`block`), or lets back there (`unblock`).
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};

use crate::{
    STARBOARD,
    board::{
        featuring,
        recount::recount,
        withdrawal::{detached, remove_copy},
    },
    configuration::settings,
    entries_as_json,
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_progression::{
    starboard_config as config,
    starboard_entry::{Column, Entity, Model},
};
use guild_core::{access::Own, features::sections::Sections, journal, language};
use guild_progression::member_gains::{self, Gains};
use guild_reputation::tier_roles;

#[derive(Deserialize)]
pub struct EntryInPath {
    entry_id: String,
    deed: String,
}

fn is_entry_id(id: &str) -> bool {
    (20..=40).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// The messages shown of members just excluded leave the starboard, one after the other
/// to stay within what Discord allows.
pub(crate) async fn take_off_those_of(
    db: &ADb,
    guild_id: &str,
    author_ids: &[String],
    board_id: Option<&str>,
) -> Result<(), DbErr> {
    let shown = search!(Entity => GuildId eq guild_id, StarMessageId not_null,
        AuthorId in (author_ids.to_vec()))
    .all(db)
    .await?;
    if shown.is_empty() {
        return Ok(());
    }
    let ids = shown.iter().map(|entry| entry.id.as_str());
    detached().filter(Column::Id.is_in(ids)).exec(db).await?;
    for entry in &shown {
        remove_copy(guild_id, entry, board_id, "GUARD").await;
    }
    tell_pages(guild_id, live_updates::STARBOARD);
    Ok(())
}

/// Takes the message off, whatever its votes, and what it earned its author.
async fn block(
    engine: &AEngine,
    guild_id: &str,
    entry: &Model,
    decided_by: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let taken_off = detached()
        .col_expr(Column::BlockedAt, Expr::value(now()))
        .col_expr(Column::BlockedById, Expr::value(decided_by))
        .filter(Column::Id.eq(entry.id.as_str()))
        .filter(Column::BlockedAt.is_null())
        .exec(db)
        .await?;
    let saved = search!(config::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let board_id = saved.as_ref().and_then(|saved| saved.channel_id.as_deref());
    // Otherwise somebody else has just taken it off, and told it.
    if taken_off.rows_affected > 0 {
        remove_copy(guild_id, entry, board_id, "STAFF").await;
    }
    take_reward_back(engine, guild_id, entry).await?;

    let tiers = saved.map_or_else(Vec::new, |saved| settings::tier_roles(&saved.tiers));
    if tiers.is_empty() {
        return Ok(());
    }
    let author = entry.author_id.as_str();
    let featured = featuring::count_of(db, guild_id, author).await?;
    let lang = language::spoken_on(db, guild_id).await;
    let reason = lang.get("bot.starboard_tier_audit_lost");
    let taken = tier_roles::take_lost(guild_id, &tiers, author, featured, &reason).await;
    if let Err(error) = taken {
        tracing::warn!(%error, author, "paliers des messages à la une non recalculés");
    }
    Ok(())
}

/// The message counts as never paid: let back, it is paid again. Two decisions at once
/// take its reward back only once.
async fn take_reward_back(engine: &AEngine, guild_id: &str, entry: &Model) -> Result<(), DbErr> {
    let unpaid = Entity::update_many()
        .col_expr(Column::RewardedAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(Column::XpGranted, Expr::value(0))
        .col_expr(Column::CoinsGranted, Expr::value(0))
        .filter(Column::Id.eq(entry.id.as_str()))
        .filter(Column::RewardedAt.is_not_null())
        .filter(Column::XpGranted.eq(entry.xp_granted))
        .filter(Column::CoinsGranted.eq(entry.coins_granted))
        .exec(&engine.db)
        .await?;
    if unpaid.rows_affected > 0 {
        let given = Gains {
            xp: i64::from(entry.xp_granted),
            coins: i64::from(entry.coins_granted),
        };
        member_gains::take_back(engine, guild_id, &entry.author_id, given).await;
    }
    Ok(())
}

/// Lets the message back. Its votes are counted at once, aside, and it is posted again when
/// they are enough.
async fn unblock(engine: &AEngine, guild_id: &str, entry: &Model) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::BlockedAt, Expr::value(None::<NaiveDateTime>))
        .col_expr(Column::BlockedById, Expr::value(None::<String>))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(entry.id.as_str()))
        .exec(&engine.db)
        .await?;
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    let (channel_id, message_id) = (entry.channel_id.clone(), entry.message_id.clone());
    run_in_background("votes d'un message de nouveau admis à la une", async move {
        let counted = recount(&engine, &guild_id, &channel_id, &message_id).await;
        tell_pages(&guild_id, live_updates::STARBOARD);
        counted
    });
    Ok(())
}

/// `POST /starboard/entries/{entry_id}/{deed}`: by an administrator, or who moderates the
/// starboard.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(EntryInPath { entry_id, deed }): Path<EntryInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let sections = Sections::of(db, &member, STARBOARD).await?;
    let refused = |status, why: &str| Failure::because(status, why);
    let blocks = match deed.as_str() {
        "block" => true,
        "unblock" => false,
        _ => return Err(refused(StatusCode::NOT_FOUND, "api.route_not_found")),
    };
    if !is_entry_id(&entry_id) {
        let why = "api.message_identifier_invalid";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    if !member.access.can_manage_settings()
        && !sections.may_moderate(STARBOARD, member.access.can_moderate())
    {
        return Err(refused(StatusCode::FORBIDDEN, "api.moderators_only"));
    }
    // One of another server isn't found.
    let read = || search!(Entity => Id eq entry_id.as_str(), GuildId eq guild_id).first(db);
    let missing = || refused(StatusCode::NOT_FOUND, "api.message_not_found");
    let entry = read().await?.ok_or_else(missing)?;
    if blocks {
        block(&engine, guild_id, &entry, &member.session.user_id).await?;
    } else {
        unblock(&engine, guild_id, &entry).await?;
    }
    tell_pages(guild_id, live_updates::STARBOARD);

    let message_id = entry.message_id.as_str();
    let (action, details) = if blocks {
        (
            "Retrait d'un message à la une",
            format!("Message {message_id} retiré de la une, sans retour possible."),
        )
    } else {
        (
            "Retour d'un message à la une",
            format!("Message {message_id} de nouveau admis à la une."),
        )
    };
    let told = journal::Entry {
        module: "Starlight",
        action,
        details: &details,
        kind: "Manuel",
        channel_id: Some(&entry.channel_id),
    };
    journal::note(db, &member, told).await;
    let entries = [read().await?.ok_or_else(missing)?];
    let shown = entries_as_json(db, guild_id, &entries).await?;
    Ok(Json(json!({ "entry": shown.first() })).into_response())
}
