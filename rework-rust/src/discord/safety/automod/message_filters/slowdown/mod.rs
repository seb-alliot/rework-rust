//! A channel where everybody writes at once is slowed down for a while: before anybody is
//! at fault, or instead of sanctioning each of those who spam together.
// Bot: groupSpamSlowmode.ts.
mod activity;
mod kept;

pub use kept::lift_overdue;

use runique::{
    chrono::{TimeDelta, Utc},
    prelude::{Duration, tracing},
    translation::Lang,
};

use super::posted::Posted;
use crate::admin_lock::notices::field;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::{
        channel_changes::{ChannelSettings, edit, settings_of},
        server::kind,
    },
};
use entities_protection::auto_mod_config::Model as Filters;
use guild_core::staff_server::{self, Alert};
use guild_discord_logs::event_channel::publish;
use guild_moderation::bot_texts::said;
use kept::Slowed;

/// How many members have to spam within the window for it to be a spam of a group.
const LEAST_SPAMMERS: usize = 3;
const SPAM_WINDOW: Duration = Duration::from_secs(15);
/// The event of the journals.
const EVENT: &str = "automod_slowmode";
const YELLOW: u32 = 0xfee75c;
const MOST_NAMED: usize = 15;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Why {
    Preventive,
    Group,
}

impl Why {
    /// The texts of the bot about it: `x7_slowmode_group_title`.
    fn said(self, lang: Lang, what: &str, values: &[(&str, &str)]) -> String {
        let why = match self {
            Self::Preventive => "preventive",
            Self::Group => "group",
        };
        said(lang, &format!("x7_slowmode_{why}_{what}"), values)
    }
}

/// How slow, and for how long, as the server chose.
#[derive(Clone, Copy)]
struct Pace {
    seconds: u32,
    minutes: u32,
}

impl Pace {
    fn of(seconds: i32, minutes: i32) -> Self {
        Self {
            seconds: u32::try_from(seconds).unwrap_or(0),
            minutes: u32::try_from(minutes).unwrap_or(0),
        }
    }

    fn lasts(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }

    /// `text` with the two numbers.
    fn told(self, text: impl Fn(&[(&str, &str)]) -> String) -> String {
        let (seconds, minutes) = (self.seconds.to_string(), self.minutes.to_string());
        text(&[("seconds", &seconds), ("minutes", &minutes)])
    }
}

/// Slows the channel down when it goes too fast, whoever writes.
pub async fn prevent(posted: &Posted<'_>, filters: &Filters) {
    let why = Why::Preventive;
    let channel_id = posted.channel_id;
    if activity::is_slowed(why, channel_id) {
        return;
    }
    let window_seconds = u64::try_from(filters.preventive_slowmode_window_sec).unwrap_or(0);
    let window = Duration::from_secs(window_seconds);
    let activity = activity::note(why, channel_id, posted.author.id(), window);
    let reaches = |count: usize, least: i32| count >= usize::try_from(least).unwrap_or(0);
    if !reaches(activity.count, filters.preventive_slowmode_msg_threshold)
        || !reaches(
            activity.user_ids.len(),
            filters.preventive_slowmode_min_users,
        )
    {
        return;
    }
    let pace = Pace::of(
        filters.preventive_slowmode_seconds,
        filters.preventive_slowmode_minutes,
    );
    let lang = posted.lang().await;
    if !slow_down(posted, why, pace, lang).await {
        return;
    }
    let (count, seconds) = (activity.count.to_string(), window_seconds.to_string());
    let values = [("count", count.as_str()), ("seconds", seconds.as_str())];
    let description = why.said(lang, "description", &values);
    let named = Ord::min(activity.user_ids.len(), MOST_NAMED);
    let who = ("recent", &activity.user_ids[..named]);
    tell_staff(posted, why, pace, description, who, lang).await;
}

/// Counts a member who spams. `true` once the channel is slowed down: nobody is sanctioned
/// then.
pub async fn calm_group(posted: &Posted<'_>, filters: &Filters) -> bool {
    let why = Why::Group;
    let channel_id = posted.channel_id;
    if activity::is_slowed(why, channel_id) {
        return true;
    }
    let activity = activity::note(why, channel_id, posted.author.id(), SPAM_WINDOW);
    if activity.user_ids.len() < LEAST_SPAMMERS {
        return false;
    }
    let pace = Pace::of(
        filters.spam_group_slowmode_seconds,
        filters.spam_group_slowmode_minutes,
    );
    let lang = posted.lang().await;
    if !slow_down(posted, why, pace, lang).await {
        // Another message of the same burst may have done it meanwhile.
        return activity::is_slowed(why, channel_id);
    }
    let description = why.said(lang, "description", &[]);
    let who = ("members", activity.user_ids.as_slice());
    tell_staff(posted, why, pace, description, who, lang).await;
    true
}

/// `false` when it wasn't done: the bot may not, the channel has no slow mode, or another
/// message did it.
async fn slow_down(posted: &Posted<'_>, why: Why, pace: Pace, lang: Lang) -> bool {
    let channel_id = posted.channel_id;
    if !activity::take(why, channel_id, pace.lasts()) {
        return false;
    }
    if !set(posted, why, pace, lang).await {
        activity::give_back(why, channel_id);
        return false;
    }
    activity::start_over(why, channel_id);
    true
}

/// A channel already slower is left as it is, and counts as slowed down.
async fn set(posted: &Posted<'_>, why: Why, pace: Pace, lang: Lang) -> bool {
    let channel_id = posted.channel_id;
    let now = match settings_of(channel_id).await {
        Ok(now) => now,
        Err(error) => {
            tracing::warn!(%error, channel_id, "mode lent du salon illisible");
            return false;
        }
    };
    if now.kind == Some(kind::ANNOUNCEMENT) {
        return false;
    }
    let previous = now.seconds_between_messages.unwrap_or(0);
    if previous >= pace.seconds {
        return true;
    }
    let slower = ChannelSettings {
        seconds_between_messages: Some(pace.seconds),
        ..ChannelSettings::default()
    };
    if let Err(error) = edit(channel_id, &slower, &why.said(lang, "reason", &[])).await {
        tracing::warn!(%error, channel_id, "mode lent refusé");
        return false;
    }
    let slowed = Slowed {
        channel_id: channel_id.to_string(),
        seconds: pace.seconds,
        previous,
        end_reason: why.said(lang, "end_reason", &[]),
        due_at: (Utc::now() + TimeDelta::minutes(pace.minutes.into())).timestamp_millis(),
    };
    kept::lift_after(posted.engine, slowed, pace.lasts()).await;
    let notice = pace.told(|values| why.said(lang, "notice", values));
    if let Err(error) = post(channel_id, &Message::text(notice)).await {
        tracing::debug!(%error, channel_id, "mode lent non annoncé");
    }
    true
}

/// The journal of the server, then that of the staff's own.
async fn tell_staff(
    posted: &Posted<'_>,
    why: Why,
    pace: Pace,
    description: String,
    (who, user_ids): (&str, &[String]),
    lang: Lang,
) {
    let name = |field: &str| said(lang, &format!("x7_slowmode_field_{field}"), &[]);
    let members: Vec<String> = user_ids.iter().map(|id| format!("<@{id}>")).collect();
    let members = match members.join(", ") {
        none if none.is_empty() => "-".to_string(),
        members => members,
    };
    let channel = format!("<#{}>", posted.channel_id);
    let told = pace.told(|values| said(lang, "x7_slowmode_field_slowmode_value", values));
    let embed = Embed {
        title: why.said(lang, "title", &[]),
        description: Some(description),
        color: YELLOW,
        fields: vec![
            field(name("channel"), &channel, true),
            field(name("slowmode"), &told, true),
            field(name(who), &members, false),
        ],
        ..Embed::default()
    };
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    publish(db, guild_id, EVENT, None, Message::embed(embed.clone())).await;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;
}
