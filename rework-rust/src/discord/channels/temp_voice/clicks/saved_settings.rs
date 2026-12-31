//! « My settings »: the owner keeps those of their channel for the next ones, finds them
//! again, or forgets them.
use runique::prelude::tracing;

use base_discord::{requests::a_few_at_once, server_content::server};
use guild_temp_voice::{
    own_settings::{self, OwnSettings},
    writing::{Origin, WriteMode},
};

use super::click::Click;
use crate::{
    actions::Stop,
    around::Around,
    channel::{OnDiscord, held::may_everyone_write},
    own_settings::lay_with_writing,
    panel::icons::CHECK,
    sub_panels::{Screen, notice, ownership::keeps_own_settings},
    texts::panel,
    turns,
};

const MOST_AT_ONCE: usize = 5;

pub async fn used(click: &mut Click<'_>, choice: &str) -> Result<(), Stop> {
    stop_others(click)?;
    let lang = click.around.lang;
    // The menu may have been shown before the server closed it.
    if !keeps_own_settings(click) {
        return Err(Stop::Told(panel(lang, "saved_disabled")));
    }
    match choice {
        "save" => save(click).await,
        "apply" => apply(click).await,
        "forget" => {
            let around = &click.around;
            own_settings::forget(around.db(), &around.guild_id, &click.call.user_id).await?;
            click
                .answers
                .tell(click.text(CHECK, "saved_done_forget"))
                .await;
            Ok(())
        }
        _ => Err(Stop::Told(panel(lang, "err_action_failed"))),
    }
}

fn stop_others(click: &Click<'_>) -> Result<(), Stop> {
    if click.is_owner() {
        return Ok(());
    }
    Err(Stop::Told(panel(click.around.lang, "err_owner_only")))
}

async fn save(click: &Click<'_>) -> Result<(), Stop> {
    let around = &click.around;
    let channel = OnDiscord::read_alone(&around.guild_id, &click.channel_id).await?;
    let open = click.open_now();
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let mut settings = OwnSettings::of_channel(
        &channel.name,
        channel.seats,
        &channel.rules,
        &open.owner_id,
        open.visibility_in_fact(&around.generators),
        WriteMode::in_fact(&open, &channel.rules, may_everyone_write),
    );
    // The staff is let in to keep an eye on the channel, unless the owner trusted them.
    let is_trusted_by_owner = |id: &String| open.origins.of(id) == Some(Origin::Trust);
    let unsure = settings
        .trusted
        .iter()
        .filter(|id| !is_trusted_by_owner(id));
    let staff = protected_among(around, unsure.cloned().collect()).await;
    settings.trusted.retain(|id| !staff.contains(id));

    let (db, user_id) = (around.db(), &click.call.user_id);
    own_settings::save(db, &around.guild_id, user_id, &settings).await?;
    let said = notice(click.text(CHECK, "saved_done_save"));
    let recap = settings.recap(around.lang);
    let screen = Screen::under(vec![said, recap], Vec::new());
    Ok(click.answers.show(screen).await?)
}

/// Those who can't be read aren't among them.
async fn protected_among(around: &Around, ids: Vec<String>) -> Vec<String> {
    let asked = ids.into_iter().map(|id| {
        let guild_id = around.guild_id.clone();
        async move {
            let member = server::member(&guild_id, &id).await;
            (id, member)
        }
    });
    let read = a_few_at_once(MOST_AT_ONCE, asked.collect()).await;
    let protected = read.into_iter().filter(|(id, member)| match member {
        Ok(member) => (**member)
            .as_ref()
            .is_some_and(|member| around.is_protected(member)),
        Err(error) => {
            tracing::warn!(%error, member_id = id, "membre autorisé du salon vocal illisible");
            false
        }
    });
    protected.map(|(id, _)| id).collect()
}

async fn apply(click: &mut Click<'_>) -> Result<(), Stop> {
    let (db, guild_id) = (click.around.db(), &click.around.guild_id);
    let saved = own_settings::read(db, guild_id, &click.call.user_id).await;
    let Some(settings) = saved else {
        return Err(Stop::Told(panel(click.around.lang, "saved_none")));
    };
    let laid = lay_on_channel(click, &settings).await;
    click.refresh_after(&laid);
    let name = if laid? {
        "saved_done_apply_reserved"
    } else {
        "saved_done_apply"
    };
    click.answers.tell(click.text(CHECK, name)).await;
    Ok(())
}

/// Gives whether the channel is reserved, which keeps its access as it is.
async fn lay_on_channel(click: &mut Click<'_>, settings: &OwnSettings) -> Result<bool, Stop> {
    let _turn = turns::wait_for_channel(&click.channel_id).await;
    // Given to someone else meanwhile, it isn't theirs to change any more.
    click.look_again()?;
    stop_others(click)?;
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    let guild_id = around.guild_id.as_str();
    let mut channel = OnDiscord::read(guild_id, channel_id).await?;
    Ok(lay_with_writing(around, &mut channel, settings).await)
}
