//! The settings of the server, as the page of the tags writes them
//! (`pages::dashboard::security::tag_automod`).
use runique::{http::request::Request as Page, prelude::*};
use sea_orm::TransactionTrait;

use super::{note, tell_changed};
use crate::formulaires::TagAutomodSettings;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_web::response::Failure;
use entities_protection::tag_automod_config::{ActiveModel, Column};
use form_shared::{save_in_row, settings_parts::names_saved, why_refused};
use guild_core::access::InGuild;

/// Saves the part of the settings the page `sent`. Whoever calls it has checked the
/// rights of the member, as for `change`.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: TagAutomodSettings,
    request: &Page,
) -> Result<(), Failure> {
    // The settings name channels and roles of this server: they stay its own
    // in a network.
    let guild_id = member.guild_id.as_str();
    save_in_row(
        sent.forms_mut(),
        TagAutomodSettings::NAME,
        "guild_id",
        guild_id,
    );
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    let written = names_saved::<TagAutomodSettings>(form.forms()).join(", ");

    // `save` changes a row: it is made for a server that never saved any.
    let transaction = engine.db.begin().await?;
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    create_or_change(&transaction, row, &[Column::GuildId]).await?;
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    transaction.commit().await?;
    finish(engine, member, &written).await;
    Ok(())
}

/// Writes the settings of `row`, those of a button; `written` names them for the
/// journal.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    mut row: ActiveModel,
    written: &str,
) -> Result<(), Failure> {
    row.guild_id = Set(member.guild_id.clone());
    create_or_change(&engine.db, row, &[Column::GuildId]).await?;
    finish(engine, member, written).await;
    Ok(())
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, written: &str) {
    let details = format!("Champs : {written}");
    note(
        &engine.db,
        member,
        "Réglages de l'automod des tags",
        &details,
    )
    .await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
}
