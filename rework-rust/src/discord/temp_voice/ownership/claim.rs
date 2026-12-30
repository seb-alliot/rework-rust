//! Taking over a channel whose owner left, from its panel or from the message in its chat.
//! The first click wins: those that follow find an owner there.
use runique::prelude::{AEngine, Duration, tokio, tracing};
use tokio::sync::oneshot::Receiver;

use base_discord::{
    requests::messages::{Message, post},
    server_content::server::Member,
};
use guild_temp_voice::{acting::Action, ownership::ClaimedBy};

use super::{
    around_of,
    change::{Changed, change_owner},
    claim_message::{ClaimMessage, Offer},
    is_there,
    notes::{note, own},
    stages::{self, Stage},
};
use crate::{
    actions::Stop,
    channel::OnDiscord,
    clicks::{asked::Asked, click::Click},
    panel::icons::{CROWN, LOCK},
    sent_message::SentMessage,
    sub_panels::ownership::{is_owner_present, why_not_claimed},
    texts::{panel, panel_with},
    turns,
};

/// How long the staff may undo a claim.
const MAY_BE_UNDONE_FOR: Duration = Duration::from_secs(600);

struct Taken {
    changed: Changed,
    /// The owner who left was choosing the next one.
    former_stage: Option<Stage>,
    /// The one in the chat, which now says who took the channel.
    message: Option<ClaimMessage>,
    /// The stage the staff may undo it from.
    undoing: Option<(u64, Receiver<()>)>,
}

pub async fn claim(click: &mut Click<'_>, asked: &Asked<'_>) -> Result<(), Stop> {
    let member = click.call.described_member();
    let done = take_over(click, asked, member.as_ref()).await;
    click.refresh_after(&done);
    let (taken, Some(member)) = (done?, member) else {
        return Ok(());
    };
    if let Some(stage @ Stage::Handover { .. }) = &taken.former_stage {
        stage.tell_taken_by(member.id()).await;
    }
    if let Some(message) = &taken.message {
        let may_be_undone = taken.undoing.is_some();
        message.tell_taken_by(member.id(), may_be_undone).await;
    }
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    if let Some((number, stopped)) = taken.undoing {
        let (engine, guild_id) = (around.engine.clone(), around.guild_id.clone());
        let channel_id = channel_id.to_string();
        stages::when_over(MAY_BE_UNDONE_FOR, stopped, async move {
            no_longer_undone(&engine, &guild_id, &channel_id, number).await;
        });
    }

    let name = [("name", member.shown_name())];
    let text = panel_with(around.lang, "claimed", &name);
    click.answers.tell(text.as_str()).await;
    // Else the message says it already.
    if taken.message.is_none()
        && let Err(error) = post(channel_id, &Message::text(text)).await
    {
        tracing::warn!(%error, channel_id, "récupération du salon vocal non annoncée");
    }
    taken.changed.note(click, &member).await;
    Ok(())
}

/// Everything is judged within the turn: the owner may come back, or another click win.
async fn take_over(
    click: &mut Click<'_>,
    asked: &Asked<'_>,
    member: Option<&Member>,
) -> Result<Taken, Stop> {
    let _turn = turns::wait_for_channel(&click.channel_id).await;
    click.look_again()?;
    let lang = click.around.lang;
    if let Err(refusal) = click.may(Action::Claim) {
        return Err(click.refuse(click.icons.before(CROWN, &refusal.said)));
    }
    if is_owner_present(click) {
        let owner = [("user", click.open.owner_id.as_str())];
        let why = panel_with(lang, "claim_taken", &owner);
        return Err(click.refuse(click.icons.before(CROWN, &why)));
    }
    // The panel can be read from outside.
    let guild_id = click.around.guild_id.clone();
    if !is_there(&guild_id, &click.channel_id, &click.call.user_id) {
        return Err(click.refuse(panel(lang, "err_join_before_claim")));
    }
    let Some(member) = member else {
        return Err(click.refuse(panel(lang, "err_profile_unreadable_formal")));
    };
    if let Some(why) = why_not_claimed(click) {
        return Err(click.refuse(click.icons.before(LOCK, &why)));
    }

    let mut channel = OnDiscord::read(&guild_id, &click.channel_id).await?;
    let changed = change_owner(click, &mut channel, member).await?;
    let former_stage = stages::end(&click.channel_id);
    let sent = match &former_stage {
        Some(Stage::Waiting(message) | Stage::Claimed { message, .. }) => {
            Some(message.sent.clone())
        }
        // A restart forgot the stage, not the message.
        _ if asked.action == "reclamer" => SentMessage::clicked(asked),
        _ => None,
    };
    let ownership = click.settings.ownership;
    let message = sent.map(|sent| ClaimMessage {
        offer: Offer {
            channel_id: click.channel_id.clone(),
            former_id: changed.former_id.clone(),
            is_for_staff: ownership.claimed_by == ClaimedBy::Staff,
            lang,
        },
        sent,
    });
    let to_undo = message
        .as_ref()
        .filter(|_| !click.is_staff && ownership.staff_may_undo);
    let undoing = to_undo.and_then(|message| {
        let stage = Stage::Claimed {
            claimant_id: member.id().to_string(),
            message: message.clone(),
        };
        let (number, _) = stages::start(&click.channel_id, stage)?;
        Some((number, stages::arm(&click.channel_id, number)?))
    });
    Ok(Taken {
        changed,
        former_stage,
        message,
        undoing,
    })
}

/// The time to undo the claim is over: its button goes.
async fn no_longer_undone(engine: &AEngine, guild_id: &str, channel_id: &str, number: u64) {
    let stage = {
        let _turn = turns::wait_for_channel(channel_id).await;
        stages::end_if(channel_id, number)
    };
    let Some(Stage::Claimed {
        claimant_id,
        message,
    }) = stage
    else {
        return;
    };
    message.tell_taken_by(&claimant_id, false).await;
    if let Some(around) = around_of(engine, guild_id).await {
        let label = own(around.lang, "claim_cancel_end");
        note(&around, channel_id, label, Vec::new()).await;
    }
}
