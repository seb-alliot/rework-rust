//! What makes the member leave: a kick, a ban, a softban. Who may be sent away is checked
//! by the caller, which also tells the member how to contest it.
use runique::chrono::TimeDelta;

use base_discord::requests::messages::Embed;
use entities_sanctions::sanction::SanctionType;
use guild_moderation::applied_sanctions::{
    Deed, duration,
    softban::{self as banned_and_back, NotDone},
};

use super::{Asked, Done};
use crate::stopped::Stopped;

/// `embed` says it is done; what happened besides is added to it.
pub async fn kick(
    asked: &Asked<'_>,
    reason_on_discord: &str,
    mut embed: Embed,
) -> Result<Done, Stopped> {
    let given = asked.give(Deed::Kick, Some(reason_on_discord)).await?;
    if given.is_none() {
        asked.add_not_recorded(&mut embed);
    }
    asked.clean_up(&mut embed, SanctionType::Kick).await;
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// The same; for good without a duration.
pub async fn ban(
    asked: &Asked<'_>,
    lasts: Option<TimeDelta>,
    reason_on_discord: &str,
    mut embed: Embed,
) -> Result<Done, Stopped> {
    let deed = Deed::Ban {
        lasts,
        erased_seconds: 0,
    };
    let given = asked.give(deed, Some(reason_on_discord)).await?;
    match (&given, lasts) {
        (Some(given), Some(_)) => {
            if let Some(end) = given.expires_at {
                let end = format!("<t:{}:F>", end.and_utc().timestamp());
                asked.add(&mut embed, "b1_auto_unban", end, false);
            }
        }
        // The record is what has the ban lifted.
        (None, Some(_)) => {
            let why = asked.said("b1_record_failed_tempban_desc", &[]);
            asked.add(&mut embed, "b1_record_failed_title", why, false);
        }
        (None, None) => asked.add_not_recorded(&mut embed),
        (Some(_), None) => {}
    }
    let kind = if lasts.is_some() {
        SanctionType::TempBan
    } else {
        SanctionType::Ban
    };
    asked.clean_up(&mut embed, kind).await;
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// How long a temporary ban lasts, said before its reason.
pub fn add_duration(asked: &Asked<'_>, embed: &mut Embed, lasts: TimeDelta) {
    let lasts = duration::in_full(lasts, asked.call.lang);
    asked.add(embed, "b1_duration", lasts, true);
}

pub async fn softban(asked: &Asked<'_>) -> Result<Done, Stopped> {
    let about = [
        ("reason", asked.reason.as_str()),
        ("mod", asked.moderator.tag.as_str()),
    ];
    let ban_reason = asked.said("x1_sanction_softban_ban_reason", &about);
    let unban_reason = asked.said("x1_sanction_softban_unban_reason", &about);
    let done =
        banned_and_back::softban(asked.db(), asked.order(), &ban_reason, &unban_reason).await;
    let given = done.map_err(|error| stopped_softban(asked, error))?;

    let mut embed = asked
        .success(
            "b1_softban_done_title",
            "b1_softban_done_desc",
            &[("user", &asked.target.tag)],
        )
        .await;
    let erased = asked.said("b1_last_7_days", &[]);
    asked.add(&mut embed, "b1_messages_deleted", erased, true);
    asked.add_reason(&mut embed);
    asked.add_id(&mut embed, given.as_ref());
    asked.clean_up(&mut embed, SanctionType::Softban).await;
    Ok(Done {
        embed,
        is_recorded: given.is_some(),
    })
}

/// A member left banned has to be let back in by hand: a usual failure would make believe
/// that nothing was done.
pub(super) fn stopped_softban(asked: &Asked<'_>, error: NotDone) -> Stopped {
    match error {
        NotDone::StillBanned => {
            let user = [("user", asked.target.tag.as_str())];
            Stopped::Refused {
                title: "b1_softban_unban_failed_title",
                why: asked.said("b1_softban_unban_failed_desc", &user),
            }
        }
        NotDone::Failed(failure) => failure.into(),
    }
}
