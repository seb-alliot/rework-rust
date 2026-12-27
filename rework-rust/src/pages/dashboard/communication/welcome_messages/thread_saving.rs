//! Writes the thread opened for a newcomer: its settings, its messages and the choices
//! of its menu, all of them or none.
use std::collections::BTreeSet;

use runique::{prelude::*, translation::t};
use sea_orm::DatabaseTransaction;

use super::MODULE;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use entities_community_life::reaction_role_menu as role_menu;
use entities_servers::{
    welcome_menu_page as page, welcome_thread_config as thread, welcome_thread_step as step,
};
use forms_welcome_messages::{SentPage, SentThread};
use guild_core::{
    features::sections::{self, Sections},
    journal,
};

pub async fn save(
    engine: &AEngine,
    visit: &Visit,
    transaction: DatabaseTransaction,
    sent: SentThread,
) -> Result<(), Failure> {
    let guild_id = visit.guild_id();
    let counts = (sent.steps.len(), sent.pages.len());

    // The row of the settings is held until the end: two saves at once follow one another.
    let saved = create_or_change(&transaction, sent.settings, &[thread::Column::GuildId]).await?;
    replace_steps(&transaction, guild_id, sent.steps).await?;
    replace_pages(&transaction, guild_id, sent.pages).await?;
    transaction.commit().await?;

    forget_server_at_once(engine, guild_id).await;
    let details = format!(
        "Config mise à jour. Activé: {}, Salon: {}, Menu: {}. Séquence: {} message(s), menu: {} page(s)",
        saved.enabled,
        saved.channel_id.as_deref().unwrap_or("aucun"),
        saved.menu_style,
        counts.0,
        counts.1,
    );
    let entry = journal::Entry {
        module: "WelcomeThread",
        action: "Mise à jour Thread d'accueil",
        details: &details,
        kind: "Manuel",
        channel_id: saved.channel_id.as_deref(),
    };
    journal::note(&engine.db, &visit.member, entry).await;
    Ok(())
}

/// Refuses who may not set the welcome, and a server where it is off.
pub async fn check_write(engine: &AEngine, visit: &Visit) -> Result<(), Failure> {
    let member = &visit.member;
    let sections = Sections::of(&engine.db, member, MODULE).await?;
    let may_write = member.access.can_manage_settings() || sections.rights(MODULE).can_configure;
    may_write.then_some(()).ok_or_else(sections::admins_only)
}

async fn replace_steps(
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
            let why = t("api.welcome_thread_role_menu_gone");
            return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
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

/// A choice already there keeps its id, which the buttons already sent name.
async fn replace_pages(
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
