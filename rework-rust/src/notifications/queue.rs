//! The queue of private messages, which the bot empties.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::sending::PrivateMessage;
use base_database::db::now;
use entities_settings::notification_dm as queued;

/// Messages sent close together leave as one: each waits this long for others.
const GROUPED_WITHIN: TimeDelta = TimeDelta::minutes(1);
/// When the daily summary leaves, in UTC.
const SUMMARY_HOUR: u32 = 8;

/// When a queued message leaves.
pub(super) enum Leaving {
    /// With those sent within the same minute.
    Grouped,
    /// In the member's daily summary.
    WithSummary,
    /// At the bot's next pass.
    AsSoonAsPossible,
}

pub(super) async fn queue(
    db: &ADb,
    message: &PrivateMessage,
    leaving: Leaving,
) -> Result<(), DbErr> {
    let at = now();
    let send_after = match leaving {
        Leaving::WithSummary => next_summary(at),
        Leaving::AsSoonAsPossible => at,
        Leaving::Grouped => {
            // Joins the messages already waiting, to leave with them.
            let waiting = search!(queued::Entity =>
                UserId eq message.user_id.as_str(), Digest eq false, ClaimedAt isnull,
                asc SendAfter)
            .into_select()
            .select_only()
            .column(queued::Column::SendAfter)
            .into_tuple::<NaiveDateTime>()
            .one(db)
            .await?;
            waiting.unwrap_or(at + GROUPED_WITHIN)
        }
    };
    queued::ActiveModel {
        user_id: Set(message.user_id.clone()),
        guild_id: Set(message.guild_id.clone()),
        kind: Set(message.kind.name.to_string()),
        category: Set(message.kind.category.to_string()),
        title: Set(message.title.clone()),
        message: Set(message.message.clone()),
        severity: Set(message.severity.name().to_string()),
        link: Set(message.link.clone()),
        digest: Set(matches!(leaving, Leaving::WithSummary)),
        send_after: Set(send_after),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// The next time the daily summary leaves after `at`.
fn next_summary(at: NaiveDateTime) -> NaiveDateTime {
    let today = at.date().and_hms_opt(SUMMARY_HOUR, 0, 0).unwrap_or(at);
    if today > at {
        today
    } else {
        today + TimeDelta::days(1)
    }
}
