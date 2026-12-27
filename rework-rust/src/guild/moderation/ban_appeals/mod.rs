//! `/api/dashboard/guilds/{guild_id}/appeals`: the sanctions members contest,
//! the settings of the appeals, the members who may not appeal anymore and how
//! often each moderator's sanctions are overturned.
//!
//! Deciding an appeal and asking its author for more stay with the bot: it
//! writes to the member on Discord and lifts the sanction there.
mod appeals;
mod change_settings;
mod settings;

use runique::prelude::Serialize;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

pub use self::{
    appeals::{read, read_one},
    change_settings::{save as save_settings, turns_module},
    settings::read as read_settings,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_sanctions::{
    ban_appeal_blacklist as blacklist, ban_appeal_sanction as contested,
    ban_appeal_sanction::AppealItemOutcome,
};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

/// The section the appeals belong to. Its routes answer with the module off:
/// the page is where it is turned on.
const BAN_APPEALS: &str = "ban_appeals";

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

#[derive(Serialize)]
pub struct EntriesAnswer<'a> {
    pub entries: Vec<ListedEntry<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedEntry<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub reason: Option<&'a str>,
    pub added_by_user_id: Option<&'a str>,
    pub added_by_tag: Option<&'a str>,
    pub created_at: String,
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
    let entries: Vec<_> = entries
        .iter()
        .map(|entry| ListedEntry {
            id: &entry.id,
            guild_id: &entry.guild_id,
            user_id: &entry.user_id,
            reason: entry.reason.as_deref(),
            added_by_user_id: entry.added_by_user_id.as_deref(),
            added_by_tag: entry.added_by_tag.as_deref(),
            created_at: iso_date(&entry.created_at),
        })
        .collect();
    Ok(Json(EntriesAnswer { entries }).into_response())
}

/// Lets the member `user_id` appeal again. Whoever calls it may change the settings
/// of the server.
pub async fn remove_from_blacklist(
    engine: &AEngine,
    member: &InGuild,
    user_id: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    blacklist::Entity::delete_many()
        .filter(blacklist::Column::GuildId.eq(data_id))
        .filter(blacklist::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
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

#[derive(Serialize)]
pub struct StatsAnswer<'a> {
    pub stats: Vec<ListedModerator<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedModerator<'a> {
    pub moderator_user_id: &'a str,
    pub moderator_tag: Option<&'a str>,
    pub contested: u32,
    pub overturned: u32,
    pub upheld: u32,
    pub pending: u32,
    pub overturn_rate: u32,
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
    let mut places: HashMap<String, usize> = HashMap::new();
    for (moderator_id, moderator_tag, outcome) in sanctions {
        let Some(moderator_id) = moderator_id else {
            continue;
        };
        let at = if let Some(at) = places.get(&moderator_id) {
            *at
        } else {
            places.insert(moderator_id.clone(), moderators.len());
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
        };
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

    let stats: Vec<_> = moderators
        .iter()
        .map(|moderator| {
            let share = f64::from(moderator.overturned) / f64::from(moderator.contested);
            ListedModerator {
                moderator_user_id: &moderator.moderator_id,
                moderator_tag: moderator.moderator_tag.as_deref(),
                contested: moderator.contested,
                overturned: moderator.overturned,
                upheld: moderator.upheld,
                pending: moderator.pending,
                overturn_rate: (share * 100.0 + 0.5).floor() as u32,
            }
        })
        .collect();
    Ok(Json(StatsAnswer { stats }).into_response())
}
