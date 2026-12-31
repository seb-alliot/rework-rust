//! The accounts of one person, as the staff linked them: they count for one entrant when
//! the server says so.
use runique::{prelude::*, sea_orm::Condition};

use base_database::data_server::data_server;
use entities_sanctions::linked_account::{self as linked, LinkedAccountStatus};

/// The other accounts of the member, those linked to one of them included.
pub(in crate::draws) async fn other_accounts(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Vec<String>, DbErr> {
    let mut known = vec![user_id.to_string()];
    let mut asked = 0;
    while asked < known.len() {
        let latest: Vec<&str> = known[asked..].iter().map(String::as_str).collect();
        let is_one_of_them = Condition::any()
            .add(linked::Column::User1Id.is_in(latest.iter().copied()))
            .add(linked::Column::User2Id.is_in(latest.iter().copied()));
        let links = search!(linked::Entity =>
            GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
        .into_select()
        .select_only()
        .columns([linked::Column::User1Id, linked::Column::User2Id])
        .filter(is_one_of_them)
        .into_tuple::<(String, String)>()
        .all(db)
        .await?;
        asked = known.len();
        for account in links.into_iter().flat_map(|(one, other)| [one, other]) {
            if !known.contains(&account) {
                known.push(account);
            }
        }
    }
    known.remove(0);
    Ok(known)
}

/// One candidate for each person, the first to have entered, when the server counts the
/// linked accounts for one: a link may have been made since they entered.
pub(in crate::draws) async fn one_by_person(
    db: &ADb,
    guild_id: &str,
    candidates: Vec<String>,
) -> Vec<String> {
    if candidates.len() < 2 {
        return candidates;
    }
    let data_id = data_server(db, guild_id).await;
    let links = search!(linked::Entity =>
        GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
    .into_select()
    .select_only()
    .columns([linked::Column::User1Id, linked::Column::User2Id])
    .into_tuple::<(String, String)>()
    .all(db)
    .await;
    let links = match links {
        Ok(links) => links,
        Err(error) => {
            // Better the same person twice than a draw without winner.
            tracing::error!(%error, guild_id, "comptes liés non lus");
            return candidates;
        }
    };
    let mut parents: HashMap<&str, &str> = HashMap::new();
    for (one, other) in &links {
        let (one, other) = (first_account(&parents, one), first_account(&parents, other));
        if one != other {
            parents.insert(Ord::max(one, other), Ord::min(one, other));
        }
    }
    let mut seen = HashSet::new();
    let kept = candidates
        .iter()
        .filter(|user_id| seen.insert(first_account(&parents, user_id.as_str())));
    kept.cloned().collect()
}

/// The account all those linked to `user_id` lead to.
fn first_account<'a>(parents: &HashMap<&'a str, &'a str>, user_id: &'a str) -> &'a str {
    let mut account = user_id;
    while let Some(parent) = parents.get(account) {
        account = parent;
    }
    account
}
