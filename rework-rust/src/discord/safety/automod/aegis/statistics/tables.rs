//! The tables the counts go to, and how a line adds to the one already there: two bots
//! write the same lines, so nothing is read before being written.
//!
//! Each belongs to its own server, even in a network (`LOCAL_MODELS` of `networkScope.ts`).
use std::{hash::Hash, ops::AddAssign};

use runique::prelude::*;
use sea_query::OnConflict;

use super::Waiting;
use base_database::db::now;
use discord_shared::server::counts::adding_up::sum;
use entities_protection::{
    aegis_hourly_stat as hourly, aegis_member_daily_stat as daily, aegis_topic_daily_stat as topic,
};

/// The counts of one line, without what tells it from the others.
pub trait Counts: AddAssign + Default + Send + Sync + 'static {
    type Key: Eq + Hash + Send + Sync;
    type Row: ActiveModelTrait + Send;

    /// Those that wait.
    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self>;

    fn row(&self, key: &Self::Key) -> Self::Row;

    /// What becomes of the line already there.
    fn on_conflict() -> OnConflict;
}

/// Adds each of the `counts` to the line that has the same `key`.
fn added_to<C: ColumnTrait>(key: &[C], counts: &[C], updated_at: C) -> OnConflict {
    let mut added = OnConflict::columns(key.iter().copied());
    for count in counts {
        added.value(*count, sum(*count));
    }
    added.update_column(updated_at);
    added
}

/// What a member wrote in a day. The toxicities are added up, in thousandths.
#[derive(Clone, Copy, Default)]
pub struct MemberDay {
    pub analyzed: i32,
    pub toxic: i32,
    pub toxicity_milli: i32,
    pub emotion_analyzed: i32,
    pub joy: i32,
    pub sad: i32,
    pub anger: i32,
    pub fear: i32,
    pub surprise: i32,
    pub neutral: i32,
}

impl AddAssign for MemberDay {
    fn add_assign(&mut self, more: Self) {
        self.analyzed += more.analyzed;
        self.toxic += more.toxic;
        self.toxicity_milli += more.toxicity_milli;
        self.emotion_analyzed += more.emotion_analyzed;
        self.joy += more.joy;
        self.sad += more.sad;
        self.anger += more.anger;
        self.fear += more.fear;
        self.surprise += more.surprise;
        self.neutral += more.neutral;
    }
}

impl Counts for MemberDay {
    type Key = (String, NaiveDate, String);
    type Row = daily::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.member_days
    }

    fn row(&self, (guild_id, date, user_id): &Self::Key) -> Self::Row {
        daily::ActiveModel {
            guild_id: Set(guild_id.clone()),
            date_key: Set(date.to_string()),
            user_id: Set(user_id.clone()),
            analyzed: Set(self.analyzed),
            toxic: Set(self.toxic),
            toxicity_milli: Set(self.toxicity_milli),
            emotion_analyzed: Set(self.emotion_analyzed),
            joy: Set(self.joy),
            sad: Set(self.sad),
            anger: Set(self.anger),
            fear: Set(self.fear),
            surprise: Set(self.surprise),
            neutral: Set(self.neutral),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use daily::Column;

        added_to(
            &[Column::GuildId, Column::DateKey, Column::UserId],
            &[
                Column::Analyzed,
                Column::Toxic,
                Column::ToxicityMilli,
                Column::EmotionAnalyzed,
                Column::Joy,
                Column::Sad,
                Column::Anger,
                Column::Fear,
                Column::Surprise,
                Column::Neutral,
            ],
            Column::UpdatedAt,
        )
    }
}

/// What was written in a channel in an hour.
#[derive(Default)]
pub struct ChannelHour {
    /// Toxic enough for the bot to act alone.
    pub severe: i32,
    pub all: MemberDay,
}

impl AddAssign for ChannelHour {
    fn add_assign(&mut self, more: Self) {
        self.severe += more.severe;
        self.all += more.all;
    }
}

impl Counts for ChannelHour {
    type Key = (String, NaiveDate, i32, String);
    type Row = hourly::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.channel_hours
    }

    fn row(&self, (guild_id, date, hour, channel_id): &Self::Key) -> Self::Row {
        hourly::ActiveModel {
            guild_id: Set(guild_id.clone()),
            date_key: Set(date.to_string()),
            hour: Set(*hour),
            channel_id: Set(channel_id.clone()),
            analyzed: Set(self.all.analyzed),
            toxic: Set(self.all.toxic),
            severe: Set(self.severe),
            toxicity_milli: Set(self.all.toxicity_milli),
            emotion_analyzed: Set(self.all.emotion_analyzed),
            joy: Set(self.all.joy),
            sad: Set(self.all.sad),
            anger: Set(self.all.anger),
            fear: Set(self.all.fear),
            surprise: Set(self.all.surprise),
            neutral: Set(self.all.neutral),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use hourly::Column;

        added_to(
            &[
                Column::GuildId,
                Column::DateKey,
                Column::Hour,
                Column::ChannelId,
            ],
            &[
                Column::Analyzed,
                Column::Toxic,
                Column::Severe,
                Column::ToxicityMilli,
                Column::EmotionAnalyzed,
                Column::Joy,
                Column::Sad,
                Column::Anger,
                Column::Fear,
                Column::Surprise,
                Column::Neutral,
            ],
            Column::UpdatedAt,
        )
    }
}

/// The messages of a channel about a topic, in a day.
#[derive(Default)]
pub struct TopicDay {
    pub messages: i32,
}

impl AddAssign for TopicDay {
    fn add_assign(&mut self, more: Self) {
        self.messages += more.messages;
    }
}

impl Counts for TopicDay {
    type Key = (String, NaiveDate, String, String);
    type Row = topic::ActiveModel;

    fn lines(waiting: &mut Waiting) -> &mut HashMap<Self::Key, Self> {
        &mut waiting.topic_days
    }

    fn row(&self, (guild_id, date, channel_id, topic): &Self::Key) -> Self::Row {
        topic::ActiveModel {
            guild_id: Set(guild_id.clone()),
            date_key: Set(date.to_string()),
            channel_id: Set(channel_id.clone()),
            topic: Set(topic.clone()),
            messages: Set(self.messages),
            updated_at: Set(now()),
            ..Default::default()
        }
    }

    fn on_conflict() -> OnConflict {
        use topic::Column;

        added_to(
            &[
                Column::GuildId,
                Column::DateKey,
                Column::ChannelId,
                Column::Topic,
            ],
            &[Column::Messages],
            Column::UpdatedAt,
        )
    }
}
