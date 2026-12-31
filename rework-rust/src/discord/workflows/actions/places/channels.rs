//! What an automation changes of a channel.
use super::{LONGEST_NAME, reason, text_in};
use crate::{
    effects::{Around, Refused},
    reading::found::{by_discord, given, given_place},
};
use base_discord::{
    requests::changes::Target,
    rights::permissions::{SEND_MESSAGES, SEND_MESSAGES_IN_THREADS},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::{self, RuleChange},
        channels,
    },
};
use base_writing::sent_values::cut_text;
use guild_workflows::{
    effects::ActionCall,
    graph::catalog,
    values::{ChannelValue, as_number},
};

/// Closes the channel to those who only have the role of everybody, or leaves them to the
/// rules of the server again.
pub(super) async fn set_lock(
    around: &Around<'_>,
    call: ActionCall<'_>,
    is_locked: bool,
) -> Result<(), Refused> {
    const WRITING: u128 = SEND_MESSAGES | SEND_MESSAGES_IN_THREADS;

    let place = given_place(around, given(call.inputs, "channel")).await?;
    let action = catalog::node(call.kind).map_or(call.kind, |node| node.label.as_str());
    if place.is_thread() {
        let why = "un fil ne se verrouille pas, choisissez un salon";
        return Err(Refused::of(action, why));
    }
    // As it is now: the rule is written whole, over the one it has.
    let found = channels::read(&place.id).await.map_err(by_discord)?;
    let Some(found) = found else {
        let why = format!("{} est introuvable", place.name);
        return Err(Refused::of(action, why));
    };
    let change = if is_locked {
        RuleChange {
            deny: WRITING,
            ..RuleChange::default()
        }
    } else {
        RuleChange {
            unset: WRITING,
            ..RuleChange::default()
        }
    };
    let everyone = Target::Role(around.here);
    let now = found.rule_of(around.here);
    let reason = reason(around).await;
    channel_rules::change(&place.id, everyone, now, change, &reason)
        .await
        .map_err(by_discord)
}

pub(super) async fn slow_down(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    /// Six hours, the most Discord takes.
    const LONGEST_WAIT: f64 = 21_600.0;

    let place = given_place(around, given(call.inputs, "channel")).await?;
    let seconds = as_number(given(call.inputs, "seconds")).floor();
    let settings = ChannelSettings {
        seconds_between_messages: Some(seconds.clamp(0.0, LONGEST_WAIT) as u32),
        ..ChannelSettings::default()
    };
    channel_changes::edit(&place.id, &settings, &reason(around).await)
        .await
        .map_err(by_discord)
}

pub(super) async fn rename(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    const ACTION: &str = "Renommer un salon";

    let Some(target) = ChannelValue::read(given(call.inputs, "channel")) else {
        return Err(Refused::of(ACTION, "salon absent ou invalide"));
    };
    // As it is named now: a counter in its name may have just changed.
    let found = channels::read(&target.id).await.ok().flatten();
    let Some(found) = found else {
        let why = format!("{} est introuvable", target.name);
        return Err(Refused::of(ACTION, why));
    };
    let name = text_in(call, "name");
    let name = cut_text(name.trim(), LONGEST_NAME);
    if name.is_empty() {
        return Err(Refused::of(ACTION, "le nouveau nom est vide"));
    }
    // Discord counts a rename even to the same name, and allows two in ten minutes.
    if found.name == name {
        return Ok(());
    }
    let renamed = channels::rename(&found.id, name, &reason(around).await).await;
    renamed.map_err(|_| {
        let why = "refusé par Discord : permission « Gérer les salons » manquante";
        Refused::of(ACTION, why)
    })
}
