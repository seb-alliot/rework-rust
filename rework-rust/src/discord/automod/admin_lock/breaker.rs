//! The circuit breaker: a lock that takes back too much at once fights with something, and
//! turns itself off.
use runique::{prelude::*, translation::Lang};

use super::{
    notices::{publish_usually, red, write_to_owner},
    windows::{Window, is_too_much},
};
use base_bot::told::after_write::{ADMIN_LOCK_SETTINGS, tell_bot};
use base_discord::server_content::server::Server;
use entities_protection::auto_mod_config::{ActiveModel, Column, Entity};
use guild_moderation::bot_texts::said;

const WINDOWS: [Window; 1] = [Window {
    most: 10,
    lasts: Duration::from_secs(60),
}];

/// Counts one thing taken back. The owner is told once, and only of a lock really off.
pub async fn count(db: &ADb, server: &Server, lang: Lang) {
    let guild_id = server.id();
    if !is_too_much(&format!("{guild_id}:undone"), &WINDOWS) {
        return;
    }
    match turn_off(db, guild_id).await {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            tracing::error!(%error, guild_id, "verrou d'administration non désactivé");
            return;
        }
    }
    tracing::warn!(guild_id, "coupe-circuit du verrou d'administration");
    // The TypeScript bot keeps the settings in memory until it is told.
    tell_bot(guild_id, ADMIN_LOCK_SETTINGS);
    let text = |key: &str| said(lang, &format!("y1_adminlock_breaker_{key}"), &[]);
    let embed = red(text("title"), Some(text("desc")));
    write_to_owner(db, server, &embed).await;
    publish_usually(db, guild_id, embed).await;
}

/// `false` when it was off already.
async fn turn_off(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let off = ActiveModel {
        admin_lock_enabled: Set(false),
        ..<ActiveModel as Default>::default()
    };
    let turned_off = Entity::update_many()
        .set(off)
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::AdminLockEnabled.eq(true))
        .exec(db)
        .await?;
    Ok(turned_off.rows_affected > 0)
}
