//! Whether an action counts for a quest: where, by whom, what and when.
use runique::chrono::{Datelike, Timelike};
use runique::{prelude::*, utils::aliases::ADb};

use super::Quest;
use base_database::db::read_column;
use base_discord::server_content::server;
use base_scheduling::time_zones::zone_of;
use base_writing::sent_values::length;
use entities_servers::guild;
use guild_quests::rules::{Conditions, read_conditions};

/// What an action says of itself. What it doesn't say of a message isn't held
/// against it.
#[derive(Clone, Default)]
pub struct Action {
    /// A thread counts for the channel it is in.
    pub channel_id: Option<String>,
    pub category_id: Option<String>,
    pub content: Option<String>,
    pub attachments: usize,
    pub mentions: usize,
}

/// Judges an action for one quest after another, reading the member and the
/// time zone only when a quest asks for them, and once.
pub(super) struct Judge<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    user_id: &'a str,
    action: &'a Action,
    roles: Option<Vec<String>>,
    clock: Option<(i32, i32)>,
}

impl<'a> Judge<'a> {
    pub fn new(db: &'a ADb, guild_id: &'a str, user_id: &'a str, action: &'a Action) -> Self {
        Self {
            db,
            guild_id,
            user_id,
            action,
            roles: None,
            clock: None,
        }
    }

    pub async fn accepts(&mut self, quest: &Quest) -> Result<bool, DbErr> {
        let Some(saved) = &quest.conditions else {
            return Ok(true);
        };
        let asked = read_conditions(saved);
        if !is_in_place(&asked, self.action) || !says_enough(&asked, self.action) {
            return Ok(false);
        }
        if !asked.role_ids.is_empty() || !asked.exclude_role_ids.is_empty() {
            let roles = self.roles().await;
            let has_one = |asked: &[String]| asked.iter().any(|id| roles.contains(id));
            if !asked.role_ids.is_empty() && !has_one(&asked.role_ids)
                || has_one(&asked.exclude_role_ids)
            {
                return Ok(false);
            }
        }
        if asked.weekdays.is_empty() && asked.hour_from.is_none() {
            return Ok(true);
        }
        let (weekday, hour) = self.clock().await?;
        Ok(is_on_time(&asked, weekday, hour))
    }

    /// Those of the member; none for who can't be read.
    async fn roles(&mut self) -> &[String] {
        if self.roles.is_none() {
            let member = server::member(self.guild_id, self.user_id).await;
            let roles = member.ok().and_then(|member| {
                let member = member.as_ref().as_ref()?;
                Some(member.role_ids().map(str::to_string).collect())
            });
            self.roles = Some(roles.unwrap_or_default());
        }
        self.roles.as_deref().unwrap_or_default()
    }

    /// The day of the week, from 0 for Sunday, and the hour of the server.
    async fn clock(&mut self) -> Result<(i32, i32), DbErr> {
        if let Some(clock) = self.clock {
            return Ok(clock);
        }
        let owner = (guild::Column::Id, self.guild_id);
        let zone =
            read_column::<guild::Entity, String>(self.db, guild::Column::Timezone, owner).await?;
        let at = Utc::now().with_timezone(&zone_of(zone.as_deref()));
        let clock = (at.weekday().num_days_from_sunday() as i32, at.hour() as i32);
        self.clock = Some(clock);
        Ok(clock)
    }
}

fn is_in_place(asked: &Conditions, action: &Action) -> bool {
    let is_among =
        |ids: &[String], id: &Option<String>| id.as_ref().is_some_and(|id| ids.contains(id));
    (asked.channel_ids.is_empty() || is_among(&asked.channel_ids, &action.channel_id))
        && !is_among(&asked.exclude_channel_ids, &action.channel_id)
        && (asked.category_ids.is_empty() || is_among(&asked.category_ids, &action.category_id))
}

fn says_enough(asked: &Conditions, action: &Action) -> bool {
    if asked.require_attachment && action.attachments == 0
        || asked.require_mention && action.mentions == 0
    {
        return false;
    }
    let Some(content) = &action.content else {
        return true;
    };
    let is_long = asked
        .min_length
        .is_none_or(|shortest| length(content.trim()) >= shortest as usize);
    let lower = content.to_lowercase();
    let has_word = asked.keywords.is_empty()
        || asked
            .keywords
            .iter()
            .any(|word| str::contains(&lower, word.to_lowercase().as_str()));
    is_long && has_word && (!asked.require_link || has_link(&lower))
}

/// Whether an address follows `http://` or `https://`.
fn has_link(lower: &str) -> bool {
    ["http://", "https://"].iter().any(|start| {
        lower.match_indices(start).any(|(at, _)| {
            let after = lower[at + start.len()..].chars().next();
            after.is_some_and(|c| !c.is_whitespace())
        })
    })
}

fn is_on_time(asked: &Conditions, weekday: i32, hour: i32) -> bool {
    if !asked.weekdays.is_empty() && !asked.weekdays.contains(&weekday) {
        return false;
    }
    match (asked.hour_from, asked.hour_to) {
        // The hours may go past midnight.
        (Some(from), Some(to)) if from < to => (from..to).contains(&hour),
        (Some(from), Some(to)) => hour >= from || hour < to,
        _ => true,
    }
}
