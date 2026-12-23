//! `/api/dashboard/guilds/{guild_id}/appeals`: the sanctions members contest,
//! the settings of the appeals, the members who may not appeal anymore and how
//! often each moderator's sanctions are overturned.
//!
//! Deciding an appeal and asking its author for more stay with the bot: it
//! writes to the member on Discord and lifts the sanction there.
mod appeals;
mod change_settings;
mod settings;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

pub use self::{
    appeals::{read, read_one},
    change_settings::change as write_settings,
    settings::read as read_settings,
};
use crate::guild::{access::InGuild, features::sections::Sections, network::data_server};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, response::Failure},
    entities::{
        ban_appeal_blacklist as blacklist,
        ban_appeal_sanction::{self as contested, AppealItemOutcome},
    },
};

/// The section the appeals belong to. Its routes answer with the module off:
/// the page is where it is turned on.
const BAN_APPEALS: &str = "ban_appeals";

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Refuses those who neither administer the dashboard nor moderate the
/// appeals.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let rights = Sections::of_any_module(db, member)
        .await?
        .rights(BAN_APPEALS);
    if rights.can_moderate {
        Ok(())
    } else {
        let why = t("api.appeals_moderators_only");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// `GET /appeals/blacklist`: the members who may not appeal anymore, the
/// latest first.
pub async fn read_blacklist(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let entries = blacklist::Entity::find()
        .filter(blacklist::Column::GuildId.eq(data_id))
        .order_by_desc(blacklist::Column::CreatedAt)
        .all(db)
        .await?;
    let entries: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "guildId": entry.guild_id,
                "userId": entry.user_id,
                "reason": entry.reason,
                "addedByUserId": entry.added_by_user_id,
                "addedByTag": entry.added_by_tag,
                "createdAt": iso_date(&entry.created_at),
            })
        })
        .collect();
    Ok(Json(json!({ "entries": entries })).into_response())
}

/// `DELETE /appeals/blacklist/{user_id}`: the member may appeal again. For
/// the administrators.
pub async fn remove_from_blacklist(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    blacklist::Entity::delete_many()
        .filter(blacklist::Column::GuildId.eq(data_id))
        .filter(blacklist::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// What became of the contested sanctions of one moderator.
struct Contested {
    moderator_id: String,
    moderator_tag: Option<String>,
    contested: u32,
    overturned: u32,
    upheld: u32,
    pending: u32,
}

/// `GET /appeals/moderator-stats`: for each moderator, how many of their
/// sanctions were contested and how many were overturned, the most contested
/// first. A high share points at a moderator who sanctions badly.
pub async fn read_moderators(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let sanctions: Vec<(Option<String>, Option<String>, AppealItemOutcome)> =
        contested::Entity::find()
            .select_only()
            .columns([
                contested::Column::ModeratorUserId,
                contested::Column::ModeratorTag,
                contested::Column::Outcome,
            ])
            .filter(contested::Column::GuildId.eq(data_id))
            .filter(contested::Column::ModeratorUserId.is_not_null())
            .into_tuple()
            .all(db)
            .await?;

    let mut moderators: Vec<Contested> = Vec::new();
    for (moderator_id, moderator_tag, outcome) in sanctions {
        let Some(moderator_id) = moderator_id else {
            continue;
        };
        let known = moderators
            .iter()
            .position(|moderator| moderator.moderator_id == moderator_id);
        let at = known.unwrap_or_else(|| {
            // Under the tag of the first sanction read.
            moderators.push(Contested {
                moderator_id,
                moderator_tag,
                contested: 0,
                overturned: 0,
                upheld: 0,
                pending: 0,
            });
            moderators.len() - 1
        });
        let moderator = &mut moderators[at];
        moderator.contested += 1;
        match outcome {
            AppealItemOutcome::Archived | AppealItemOutcome::Deleted => moderator.overturned += 1,
            AppealItemOutcome::Pending => moderator.pending += 1,
            AppealItemOutcome::Upheld | AppealItemOutcome::Locked => moderator.upheld += 1,
        }
    }
    // Stable: moderators as contested as each other keep the order read.
    moderators.sort_by_key(|moderator| std::cmp::Reverse(moderator.contested));

    let stats: Vec<Value> = moderators
        .iter()
        .map(|moderator| {
            let share = f64::from(moderator.overturned) / f64::from(moderator.contested);
            json!({
                "moderatorUserId": moderator.moderator_id,
                "moderatorTag": moderator.moderator_tag,
                "contested": moderator.contested,
                "overturned": moderator.overturned,
                "upheld": moderator.upheld,
                "pending": moderator.pending,
                // Rounded as JavaScript does.
                "overturnRate": (share * 100.0 + 0.5).floor() as u32,
            })
        })
        .collect();
    Ok(Json(json!({ "stats": stats })).into_response())
}
