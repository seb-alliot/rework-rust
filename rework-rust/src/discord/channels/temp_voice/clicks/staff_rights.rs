//! What the staff may do in the channels of others, set from the panel by an administrator.
use runique::prelude::tracing;

use discord_shared::checks::failures::Failed;
use guild_temp_voice::{
    acting::Role,
    settings::{ModuleSettings, save_staff_rights},
};

use super::{click::Click, doors};
use crate::{
    panel::{icons::LOCK, menus::chosen_rights},
    sub_panels::Tab,
    texts::panel,
};

pub async fn change(click: &mut Click<'_>, values: &[String]) -> Result<(), Failed> {
    if click.role != Role::Admin {
        let why = click.text(LOCK, "err_admin_only_settings");
        click.answers.tell(why).await;
        return Ok(());
    }
    let around = &click.around;
    let given = chosen_rights(values);
    let guild_id = around.guild_id.as_str();
    if let Err(error) = save_staff_rights(&around.engine, guild_id, &given).await {
        tracing::error!(%error, guild_id, "réglages des modérateurs non enregistrés");
        let why = panel(around.lang, "err_settings_not_saved");
        click.answers.tell(why).await;
        return Ok(());
    }
    // Read again: the panel shows what was written.
    click.settings = ModuleSettings::read(around.db(), guild_id).await;
    doors::open(click, Tab::Channel).await
}
