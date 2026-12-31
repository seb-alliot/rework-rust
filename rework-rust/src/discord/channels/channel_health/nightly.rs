//! Every night, each server that asked for it has its channels judged: those with too many
//! messages or too few get an alert, and what the server chose to leave to the bot is done at
//! once.
// Bot: channelHealthService.ts, `runChannelHealthAnalysis`.
use runique::{
    aliases::ADb,
    chrono::{Datelike, TimeDelta},
    prelude::*,
    sea_orm::Condition,
    translation::Lang,
};

use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_scheduling::calendar::is_hour_in_paris;
use base_writing::format::rounded;
use discord_shared::{
    checks::failures::Failed,
    language::said_with,
    server::servers::{is_still_served, runs},
};
use entities_channels::{
    channel_health_alert as alert,
    channel_health_alert::{ChannelHealthAlertStatus as Status, ChannelHealthAlertType as Kind},
    channel_health_archive as archive, channel_health_config as settings,
};
use guild_analytics::activity::activity_heatmap::reading_zone;
use guild_channels::health::{
    channel_analysis::{Analysis, JudgedChannel, State, judge},
    channel_health::CHANNEL_HEALTH,
    moved_channels::{put_away, split},
};
use guild_core::{language::spoken_on, network::data_server};

use crate::digest;

/// On the clocks of Paris.
const HOUR: u32 = 4;
/// The mode that leaves it to the bot.
const BY_ITSELF: &str = "AUTO";

pub async fn judge_everywhere(engine: &AEngine) -> Result<(), Failed> {
    if !is_hour_in_paris(HOUR) {
        return Ok(());
    }
    let watched: Vec<String> = search!(settings::Entity => Enabled eq true)
        .into_select()
        .select_only()
        .column(settings::Column::GuildId)
        .into_tuple()
        .all(&engine.db)
        .await?;
    for guild_id in watched {
        if !is_still_served(&guild_id).await {
            continue;
        }
        if let Err(failure) = judge_server(engine, &guild_id).await {
            tracing::error!(%failure, guild_id, "santé des salons non analysée");
        }
    }
    Ok(())
}

async fn judge_server(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let db = &engine.db;
    if !runs(engine, guild_id, CHANNEL_HEALTH).await? {
        return Ok(());
    }
    let Some(analysis) = judge(db, guild_id).await? else {
        return Ok(());
    };
    let night = Night {
        engine,
        guild_id,
        data_id: data_server(db, guild_id).await,
        lang: spoken_on(db, guild_id).await,
        since: now() - TimeDelta::days(analysis.settings.analysis_period_days.into()),
        analysis: &analysis,
    };
    night.see_to_overloaded().await?;
    night.see_to_quiet().await?;

    // The channels are judged every night, but only told on the day chosen, on the clocks of
    // the server.
    let settings = &analysis.settings;
    let zone = reading_zone(db, guild_id, None).await?;
    let today = Utc::now().with_timezone(&zone).weekday();
    let is_the_day = today.num_days_from_sunday() as i32 == settings.weekly_digest_day;
    if let Some(channel_id) = &settings.alert_channel_id
        && settings.weekly_digest_enabled
        && is_the_day
    {
        digest::send(night.lang, guild_id, channel_id, &analysis).await?;
    }
    Ok(())
}

/// The analysis of a server, and what is decided from it.
struct Night<'a> {
    engine: &'a AEngine,
    guild_id: &'a str,
    /// The server the alerts and the archives are kept under.
    data_id: String,
    lang: Lang,
    /// What was done since then isn't done again.
    since: NaiveDateTime,
    analysis: &'a Analysis,
}

/// What is suggested about a channel, or was done.
struct Decision {
    kind: Kind,
    is_done: bool,
    /// The channel created.
    result_channel_id: Option<String>,
    reason: String,
}

impl Night<'_> {
    fn db(&self) -> &ADb {
        &self.engine.db
    }

    async fn see_to_overloaded(&self) -> Result<(), Failed> {
        let by_itself = self.analysis.settings.split_mode == BY_ITSELF;
        for channel in self.analysis.in_state(State::Overloaded) {
            let kinds = [Kind::SplitSuggested, Kind::SplitAuto];
            if self.was_told(channel, kinds.to_vec()).await? {
                continue;
            }
            let created = if by_itself {
                let created = split(self.engine, self.guild_id, &channel.channel_id).await;
                created.map_err(|why| self.not_done(channel, &why)).ok()
            } else {
                None
            };
            let [messages, people] = [channel.avg_msg_per_day, channel.unique_users_avg]
                .map(|mean| format!("{mean:.0}"));
            let values = [("perDay", messages.as_str()), ("users", &people)];
            let decision = Decision {
                kind: if by_itself {
                    Kind::SplitAuto
                } else {
                    Kind::SplitSuggested
                },
                is_done: created.is_some(),
                result_channel_id: created,
                reason: said_with(self.lang, "x3_chealth_reason_overloaded", &values),
            };
            self.tell(channel, decision).await?;
        }
        Ok(())
    }

    /// The dead channels, then those hardly used.
    async fn see_to_quiet(&self) -> Result<(), Failed> {
        let restored = self.lately_restored().await?;
        let mut quiet = self.analysis.in_state(State::Dead);
        quiet.extend(self.analysis.in_state(State::Underused));
        for channel in quiet {
            let kinds = [
                Kind::ArchiveSuggested,
                Kind::ArchiveAuto,
                Kind::MergeSuggested,
            ];
            // The staff found one it restored useful.
            if restored.contains(&channel.channel_id)
                || self.was_told(channel, kinds.to_vec()).await?
            {
                continue;
            }
            let is_dead = channel.status == State::Dead;
            let by_itself = is_dead && self.analysis.settings.archive_mode == BY_ITSELF;
            let is_done = by_itself && {
                let done = put_away(self.engine, self.guild_id, &channel.channel_id).await;
                done.map_err(|why| self.not_done(channel, &why)).is_ok()
            };
            let messages = format!("{:.1}", channel.avg_msg_per_day);
            let reason = if is_dead {
                let days = self.analysis.settings.analysis_period_days.to_string();
                let values = [("perDay", messages.as_str()), ("days", &days)];
                said_with(self.lang, "x3_chealth_reason_dead", &values)
            } else {
                let people = format!("{:.0}", channel.unique_users_avg);
                let values = [("perDay", messages.as_str()), ("users", &people)];
                said_with(self.lang, "x3_chealth_reason_underused", &values)
            };
            let decision = Decision {
                kind: if by_itself {
                    Kind::ArchiveAuto
                } else {
                    Kind::ArchiveSuggested
                },
                is_done,
                result_channel_id: None,
                reason,
            };
            self.tell(channel, decision).await?;
        }
        Ok(())
    }

    fn not_done(&self, channel: &JudgedChannel, why: &impl std::fmt::Debug) {
        let (guild_id, channel_id) = (self.guild_id, &channel.channel_id);
        tracing::warn!(?why, guild_id, channel_id, "salon laissé tel quel");
    }

    /// Whether an alert of these `kinds` already waits for the staff, or was followed lately.
    async fn was_told(&self, channel: &JudgedChannel, kinds: Vec<Kind>) -> Result<bool, DbErr> {
        let followed_lately = Condition::all()
            .add(alert::Column::Status.eq(Status::Applied))
            .add(alert::Column::CreatedAt.gte(self.since));
        let waiting_or_followed = Condition::any()
            .add(alert::Column::Status.eq(Status::Pending))
            .add(followed_lately);
        let known = search!(alert::Entity =>
            GuildId eq self.data_id.as_str(), ChannelId eq channel.channel_id.as_str(),
            Kind in (kinds))
        .filter(waiting_or_followed)
        .count(self.db())
        .await?;
        Ok(known > 0)
    }

    async fn lately_restored(&self) -> Result<HashSet<String>, DbErr> {
        let restored: Vec<String> = search!(archive::Entity =>
            GuildId eq self.data_id.as_str(), RestoredAt gte self.since)
        .into_select()
        .select_only()
        .column(archive::Column::ChannelId)
        .into_tuple()
        .all(self.db())
        .await?;
        Ok(restored.into_iter().collect())
    }

    /// Writes the alert, and tells the automations of it.
    async fn tell(&self, channel: &JudgedChannel, decision: Decision) -> Result<(), DbErr> {
        let Decision {
            kind,
            is_done,
            result_channel_id,
            reason,
        } = decision;
        let mut told = alert::ActiveModel {
            guild_id: Set(self.data_id.clone()),
            channel_id: Set(channel.channel_id.clone()),
            channel_name: Set(Some(channel.channel_name.clone())),
            kind: Set(kind),
            status: Set(if is_done {
                Status::Applied
            } else {
                Status::Pending
            }),
            avg_msg_per_hour: Set(channel.avg_msg_per_hour),
            avg_msg_per_day: Set(channel.avg_msg_per_day),
            unique_users_avg: Set(channel.unique_users_avg),
            peak_hour: Set(i32::try_from(channel.peak_hour).ok()),
            analysis_period: Set(self.analysis.settings.analysis_period_days),
            reason: Set(Some(reason.clone())),
            result_channel_id: Set(result_channel_id),
            resolved_at: Set(is_done.then(now)),
            ..Default::default()
        };
        // Without any, the column has its own.
        if let Some(sure) = channel.confidence {
            told.confidence = Set(sure as i32);
        }
        told.insert(self.db()).await?;
        let event = BusinessEvent::ChannelHealthAlert {
            channel_id: channel.channel_id.clone(),
            status: channel.status.name(),
            reason,
            messages_per_day: rounded(channel.avg_msg_per_day * 10.0) / 10.0,
            applied: is_done,
        };
        announce(self.guild_id, &event);
        Ok(())
    }
}
