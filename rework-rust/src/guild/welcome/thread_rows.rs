//! The messages and the choices of the welcome thread, which the page and the API replace
//! all at once.
use std::collections::BTreeSet;

use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::bad_request;
use base_web::response::Failure;
use entities_community_life::reaction_role_menu as role_menu;
use entities_servers::{welcome_menu_page as page, welcome_thread_step as step};
use forms_welcome_messages::SentPage;

/// The messages of the thread, in the place of those of the server.
pub async fn replace_steps(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    steps: Vec<step::ActiveModel>,
) -> Result<(), Failure> {
    let carried: BTreeSet<String> = steps
        .iter()
        .filter_map(|step| match &step.role_menu_id {
            Set(id) => id.clone(),
            _ => None,
        })
        .collect();
    if !carried.is_empty() {
        let wanted = carried.len() as u64;
        let carried: Vec<String> = carried.into_iter().collect();
        // One of them may have been deleted since the page was opened.
        let found = search!(role_menu::Entity => GuildId eq guild_id, Id in (carried))
            .into_select()
            .count(transaction)
            .await?;
        if found < wanted {
            return Err(bad_request("api.welcome_thread_role_menu_gone"));
        }
    }
    step::Entity::delete_many()
        .filter(step::Column::GuildId.eq(guild_id))
        .exec(transaction)
        .await?;
    if !steps.is_empty() {
        step::Entity::insert_many(steps)
            .exec_without_returning(transaction)
            .await?;
    }
    Ok(())
}

/// The choices of the menu, in the place of those of the server. One already there keeps its id, which the buttons already sent name.
pub async fn replace_pages(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    pages: Vec<SentPage>,
) -> Result<(), Failure> {
    let mut known: BTreeSet<String> = search!(page::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(page::Column::Id)
        .into_tuple::<String>()
        .all(transaction)
        .await?
        .into_iter()
        .collect();
    let mut changed = Vec::new();
    let mut added = Vec::new();
    for SentPage { id, mut row } in pages {
        match id.filter(|id| known.remove(id)) {
            Some(id) => {
                row.id = Set(id);
                changed.push(row);
            }
            None => added.push(row),
        }
    }
    if !known.is_empty() {
        page::Entity::delete_many()
            .filter(page::Column::GuildId.eq(guild_id))
            .filter(page::Column::Id.is_in(known))
            .exec(transaction)
            .await?;
    }
    for row in changed {
        row.update(transaction).await?;
    }
    for row in added {
        row.insert(transaction).await?;
    }
    Ok(())
}
