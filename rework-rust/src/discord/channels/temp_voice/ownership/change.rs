//! The channel goes from one owner to the next: their rules, their powers, who is
//! remembered, and the settings the new one keeps.
use runique::{
    prelude::{DbErr, tracing},
    translation::Lang,
};

use base_discord::{requests::changes::Target, server_content::server::Member};
use discord_shared::language::{said, said_with};
use guild_temp_voice::{
    generators::{OwnerPower, Policy},
    open::{self, TempChannel},
    own_settings,
    rights::{Transfer, handed_over},
    writing::WriteMode,
};

use super::{is_there, notes::note};
use crate::{
    actions::Stop,
    around::Around,
    channel::{OnDiscord, held::may_everyone_write},
    clicks::click::Click,
    own_settings::lay_with_writing,
    sub_panels::ownership::keeps_own_settings,
};

/// What came of it, to tell once the turn of the channel is over.
pub struct Changed {
    pub former_id: String,
    /// The channel took the settings the new owner keeps.
    has_their_settings: bool,
}

/// Gives the channel to `next`, within its turn, `click` having looked at it again and
/// `channel` being just read. Refused by Discord or by the database, nothing has changed.
pub async fn change_owner(
    click: &mut Click<'_>,
    channel: &mut OnDiscord,
    next: &Member,
) -> Result<Changed, Stop> {
    let (around, open, next_id) = (&click.around, &click.open, next.id());
    let former_id = open.owner_id.clone();
    let powers = powers_of_owner(around, channel, &former_id);
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let had_exception = open.write_exceptions.contains_key(next_id);
    let (for_next, for_former) = handed_over(&Transfer {
        powers: &powers,
        mode: open.write_mode,
        mode_in_fact: WriteMode::in_fact(open, &channel.rules, may_everyone_write),
        is_locked: channel.rules.is_locked(),
        is_former_present: is_there(&around.guild_id, &channel.id, &former_id),
        is_next_present: is_there(&around.guild_id, &channel.id, next_id),
        had_exception,
        former_in_category: channel.in_category(&former_id),
        next_in_category: channel.in_category(next_id),
    });
    let is_someone_else = former_id != next_id;

    // The database first: what it refuses would give the channel back at the next restart.
    if is_someone_else {
        save_owner(around, &channel.id, next_id).await?;
    }
    if let Err(error) = channel.write(Target::Member(next_id), for_next).await {
        if is_someone_else && let Err(error) = save_owner(around, &channel.id, &former_id).await {
            let channel_id = &channel.id;
            tracing::error!(%error, channel_id, "ancien propriétaire du salon vocal non rétabli en base");
        }
        return Err(error.into());
    }
    if is_someone_else {
        channel
            .try_to_write(Target::Member(&former_id), for_former)
            .await;
    }
    let now = open::change(&channel.id, |open| {
        open.owner_id = next_id.to_string();
        // Theirs follows the mode, like that of any owner.
        open.write_exceptions.remove(next_id);
        open.clone()
    });
    if had_exception && let Some(now) = now {
        save_exceptions(around, &channel.id, &now).await;
    }

    let mut has_their_settings = false;
    if is_someone_else {
        let (db, guild_id) = (around.db(), &around.guild_id);
        if keeps_own_settings(click)
            && let Some(settings) = own_settings::read(db, guild_id, next_id).await
        {
            lay_with_writing(around, channel, &settings).await;
            has_their_settings = true;
        }
        click.outcome.owners = Some((former_id.clone(), next_id.to_string()));
    }
    Ok(Changed {
        former_id,
        has_their_settings,
    })
}

/// Those the channel gave its owner, whatever the generator says since. Their rule removed
/// by hand, those of the main generator.
fn powers_of_owner(around: &Around, channel: &OnDiscord, owner_id: &str) -> Vec<OwnerPower> {
    if channel.has_rule_about(owner_id) {
        let (allowed, _) = channel.rules.of(owner_id);
        return OwnerPower::given_by(allowed);
    }
    let main = around.generators.iter().find(|generator| generator.is_main);
    main.map_or_else(Policy::usual, |generator| generator.policy.clone())
        .owner_powers
}

async fn save_owner(around: &Around, channel_id: &str, owner_id: &str) -> Result<(), DbErr> {
    match open::save_owner(around.db(), channel_id, owner_id).await {
        // It couldn't be written when the channel opened: there is nothing to put right.
        Err(DbErr::RecordNotUpdated) => {
            tracing::warn!(
                channel_id,
                "salon vocal absent de la base : propriétaire non gardé"
            );
            Ok(())
        }
        saved => saved,
    }
}

async fn save_exceptions(around: &Around, channel_id: &str, open: &TempChannel) {
    let exceptions = &open.write_exceptions;
    let saved = open::save_write_exceptions(around.db(), channel_id, exceptions).await;
    if let Err(error) = saved {
        tracing::warn!(%error, channel_id, "exceptions d'écriture du salon vocal non enregistrées");
    }
}

impl Changed {
    /// The settings of the new owner go to the journal, on a line of their own.
    pub async fn note(&self, click: &Click<'_>, next: &Member) {
        if !self.has_their_settings {
            return;
        }
        let around = &click.around;
        let label = label(around.lang, next);
        let whose = said(around.lang, "log_tempvoice_field_owner");
        let owners = format!("<@{}> → <@{}>", self.former_id, next.id());
        note(
            around,
            &click.channel_id,
            label,
            vec![(whose, owners, true)],
        )
        .await;
    }
}

fn label(lang: Lang, next: &Member) -> String {
    said_with(
        lang,
        "log_tempvoice_saved_applied_transfer",
        &[("name", &next.user.tag())],
    )
}
