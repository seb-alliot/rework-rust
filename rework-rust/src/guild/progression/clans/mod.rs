//! The points of the clans: what each member brings to theirs in the season,
//! what they owe, and the channel that tells of it.
pub mod clan_change;
pub mod contributions;
pub mod debts;
pub mod member_points;
pub mod points_feed;
pub(crate) mod winners_bonus;

use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use entities_community_life::clan;
use entities_sanctions::linked_account::{self as link, LinkedAccountStatus};
use entities_servers::guild;

/// Who holds the points given to a clan as a whole.
pub const WHOLE_CLAN: &str = "system_manual_points";

/// What the bot is asked before a season of clans ends: to settle the raid they fight, whose
/// points belong to it.
pub const SETTLE_RAID: &str = "raid_settled_for_season";

/// What the row of a server says of its clans.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerClans {
    pub clans_enabled: bool,
    pub current_clan_season: i32,
    pub clan_points_from_rpg: bool,
}

impl ServerClans {
    /// `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

/// A clan and the role its members have.
pub struct KnownClan {
    pub id: String,
    pub name: String,
    pub role_id: String,
}

pub async fn of_server(db: &ADb, data_id: &str) -> Result<Vec<KnownClan>, DbErr> {
    let clans: Vec<(String, String, String)> = search!(clan::Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name, clan::Column::RoleId])
        .into_tuple()
        .all(db)
        .await?;
    Ok(clans
        .into_iter()
        .map(|(id, name, role_id)| KnownClan { id, name, role_id })
        .collect())
}

/// For each account of `user_ids`, the one its points go to: the smallest
/// identifier among the accounts confirmed to be the same member's. Two lines
/// for one member would share what they brought.
pub async fn main_accounts(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, String>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let links: Vec<(String, String)> =
        search!(link::Entity => GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
            .into_select()
            .select_only()
            .columns([link::Column::User1Id, link::Column::User2Id])
            .into_tuple()
            .all(db)
            .await?;
    let mut neighbours: HashMap<&str, Vec<&str>> = HashMap::new();
    for (first, second) in &links {
        neighbours.entry(first).or_default().push(second);
        neighbours.entry(second).or_default().push(first);
    }

    let main_of = |user_id: &str| {
        let mut accounts: HashSet<&str> = HashSet::from([user_id]);
        let mut next = vec![user_id];
        while let Some(account) = next.pop() {
            for linked in neighbours.get(account).into_iter().flatten().copied() {
                if accounts.insert(linked) {
                    next.push(linked);
                }
            }
        }
        accounts.into_iter().fold(user_id, Ord::min).to_string()
    };
    Ok(user_ids
        .iter()
        .map(|user_id| ((*user_id).to_string(), main_of(user_id)))
        .collect())
}

/// [`main_accounts`] of one member.
pub async fn main_account(db: &ADb, data_id: &str, user_id: &str) -> Result<String, DbErr> {
    let mut mains = main_accounts(db, data_id, &[user_id]).await?;
    Ok(mains.remove(user_id).unwrap_or_else(|| user_id.to_string()))
}

/// Every account confirmed to be the member's, `user_id` first.
pub async fn accounts_of(db: &ADb, data_id: &str, user_id: &str) -> Result<Vec<String>, DbErr> {
    let links: Vec<(String, String)> =
        search!(link::Entity => GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
            .into_select()
            .select_only()
            .columns([link::Column::User1Id, link::Column::User2Id])
            .into_tuple()
            .all(db)
            .await?;
    let mut accounts = vec![user_id.to_string()];
    let mut place = 0;
    while let Some(account) = accounts.get(place).cloned() {
        for (first, second) in &links {
            let other = if *first == account {
                second
            } else if *second == account {
                first
            } else {
                continue;
            };
            if !accounts.contains(other) {
                accounts.push(other.clone());
            }
        }
        place += 1;
    }
    Ok(accounts)
}
