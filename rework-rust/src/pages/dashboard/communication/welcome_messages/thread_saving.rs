//! Writes the thread opened for a newcomer: its settings, its messages and the choices
//! of its menu, all of them or none.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use super::MODULE;
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use entities_servers::welcome_thread_config as thread;
use forms_welcome_messages::SentThread;
use guild_core::{
    features::sections::{self, Sections},
    journal,
};
use guild_welcome::thread_rows::{replace_pages, replace_steps};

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
