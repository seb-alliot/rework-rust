//! The sanctions of a member on their linked accounts. A copy carries the identifier of
//! the first one, `group_id`, which carries it too: the group is read, lifted, archived
//! and deleted as one.
// Bot: linkedSanctionService.ts, linkedSanctionSettings.ts, altAccountService.ts.
mod announced;
mod copies;
mod just_linked;
mod lifted;
mod settings;

use runique::{
    prelude::*,
    sea_orm::{Condition, ConnectionTrait},
};

use entities_sanctions::{
    linked_account::{Column, Entity, LinkedAccountStatus},
    linked_account_primary as primary, sanction,
};

pub(crate) use copies::copy_to_all;
pub use just_linked::{catch_up, on_arrival, on_message};
pub use lifted::lift_group_of;
pub(crate) use lifted::{lift, lift_one};
pub use settings::{Settings, of_server as settings_of};

/// Every account confirmed to be the same member's, `user_id` first, directly or through
/// others.
pub async fn accounts_of<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_id: &str,
) -> Result<Vec<String>, DbErr> {
    let mut known = vec![user_id.to_string()];
    let mut asked = 0;
    while asked < known.len() {
        let new = &known[asked..];
        let links: Vec<(String, String)> = Entity::find()
            .select_only()
            .columns([Column::User1Id, Column::User2Id])
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::Status.eq(LinkedAccountStatus::Validated))
            .filter(
                Condition::any()
                    .add(Column::User1Id.is_in(new.iter().map(String::as_str)))
                    .add(Column::User2Id.is_in(new.iter().map(String::as_str))),
            )
            .into_tuple()
            .all(db)
            .await?;
        asked = known.len();
        for (first, second) in links {
            for id in [first, second] {
                if !known.contains(&id) {
                    known.push(id);
                }
            }
        }
    }
    Ok(known)
}

/// The main one of `accounts`: the staff's choice, or else the oldest, Discord's
/// identifiers growing with time.
pub async fn main_of(
    db: &ADb,
    data_id: &str,
    accounts: &[String],
) -> Result<Option<String>, DbErr> {
    let chosen: Vec<String> = search!(primary::Entity => GuildId eq data_id, UserId in (accounts))
        .into_select()
        .select_only()
        .column(primary::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    let picked = accounts.iter().find(|id| chosen.contains(id));
    let oldest = || accounts.iter().min_by_key(|id| (id.len(), id.as_str()));
    Ok(picked.or_else(oldest).cloned())
}

/// The sanctions `ids` with those of their groups: what is done to one is done to the
/// same sanction on every linked account.
pub async fn with_their_groups(
    db: &ADb,
    data_id: &str,
    ids: &[&str],
) -> Result<Vec<String>, DbErr> {
    let mut all: Vec<String> = ids.iter().map(|id| (*id).to_string()).collect();
    if ids.is_empty() {
        return Ok(all);
    }
    let groups: Vec<Option<String>> = search!(sanction::Entity => GuildId eq data_id, Id in (ids))
        .into_select()
        .select_only()
        .column(sanction::Column::GroupId)
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    let groups: Vec<String> = groups.into_iter().flatten().collect();
    if groups.is_empty() {
        return Ok(all);
    }
    let copies: Vec<String> = search!(sanction::Entity => GuildId eq data_id, GroupId in (groups))
        .into_select()
        .select_only()
        .column(sanction::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    for id in copies {
        if !all.contains(&id) {
            all.push(id);
        }
    }
    Ok(all)
}
