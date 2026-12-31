//! The settings as sent, and what is shown of them and of an alert.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::ActiveValue,
};

use base_writing::format::iso_date;
use entities_channels::{
    channel_health_alert as alert, channel_health_archive as archive,
    channel_health_config as settings,
};

/// The settings a write changes, `None` for those it doesn't name.
#[derive(Default)]
pub struct Changes {
    pub enabled: Option<bool>,
    pub alert_channel_id: Option<Option<String>>,
    pub split_mode: Option<String>,
    pub archive_mode: Option<String>,
    pub analysis_period_days: Option<i32>,
    pub overload_msg_per_hour: Option<i32>,
    pub overload_unique_users: Option<i32>,
    pub underused_msg_per_day: Option<i32>,
    pub underused_unique_users: Option<i32>,
    pub dead_msg_per_week: Option<i32>,
    pub excluded_channel_ids: Option<Vec<String>>,
    pub archive_category_id: Option<Option<String>>,
    pub split_name_template: Option<String>,
    pub weekly_digest_enabled: Option<bool>,
    pub weekly_digest_day: Option<i32>,
}

impl Changes {
    /// `None` for a value of another type than its setting. The channels to leave out
    /// are read apart, for their own refusal.
    pub fn sent(body: &Value, excluded: Option<Vec<String>>) -> Option<Self> {
        Self::read(body, excluded).ok()
    }

    fn read(body: &Value, excluded: Option<Vec<String>>) -> Result<Self, ()> {
        let sent = Sent(body);
        Ok(Self {
            enabled: sent.switch("enabled")?,
            alert_channel_id: sent.text_or_none("alertChannelId")?,
            split_mode: sent.text("splitMode")?,
            archive_mode: sent.text("archiveMode")?,
            analysis_period_days: sent.whole("analysisPeriodDays")?,
            overload_msg_per_hour: sent.whole("overloadMsgPerHour")?,
            overload_unique_users: sent.whole("overloadUniqueUsers")?,
            underused_msg_per_day: sent.whole("underusedMsgPerDay")?,
            underused_unique_users: sent.whole("underusedUniqueUsers")?,
            dead_msg_per_week: sent.whole("deadMsgPerWeek")?,
            excluded_channel_ids: excluded,
            archive_category_id: sent.text_or_none("archiveCategoryId")?,
            split_name_template: sent.text("splitNameTemplate")?,
            weekly_digest_enabled: sent.switch("weeklyDigestEnabled")?,
            weekly_digest_day: sent.whole("weeklyDigestDay")?,
        })
    }

    pub(super) fn apply(self, row: &mut settings::ActiveModel) {
        change(&mut row.enabled, self.enabled);
        change(&mut row.alert_channel_id, self.alert_channel_id);
        change(&mut row.split_mode, self.split_mode);
        change(&mut row.archive_mode, self.archive_mode);
        change(&mut row.analysis_period_days, self.analysis_period_days);
        change(&mut row.overload_msg_per_hour, self.overload_msg_per_hour);
        change(&mut row.overload_unique_users, self.overload_unique_users);
        change(&mut row.underused_msg_per_day, self.underused_msg_per_day);
        change(&mut row.underused_unique_users, self.underused_unique_users);
        change(&mut row.dead_msg_per_week, self.dead_msg_per_week);
        change(
            &mut row.excluded_channel_ids,
            self.excluded_channel_ids.map(Some),
        );
        change(&mut row.archive_category_id, self.archive_category_id);
        change(&mut row.split_name_template, self.split_name_template);
        change(&mut row.weekly_digest_enabled, self.weekly_digest_enabled);
        change(&mut row.weekly_digest_day, self.weekly_digest_day);
    }
}

fn change<T: Into<runique::sea_orm::Value>>(column: &mut ActiveValue<T>, sent: Option<T>) {
    if let Some(sent) = sent {
        *column = Set(sent);
    }
}

/// What a write sends. Each reader gives `None` for what wasn't sent and
/// `Err` for a value of another type than its setting.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    fn switch(&self, name: &str) -> Result<Option<bool>, ()> {
        self.0
            .get(name)
            .map(|sent| sent.as_bool().ok_or(()))
            .transpose()
    }

    fn text(&self, name: &str) -> Result<Option<String>, ()> {
        let sent = self.0.get(name);
        sent.map(|sent| sent.as_str().map(str::to_string).ok_or(()))
            .transpose()
    }

    /// A text that `null` empties.
    fn text_or_none(&self, name: &str) -> Result<Option<Option<String>>, ()> {
        match self.0.get(name) {
            None => Ok(None),
            Some(Value::Null) => Ok(Some(None)),
            Some(sent) => Ok(Some(Some(sent.as_str().ok_or(())?.to_string()))),
        }
    }

    fn whole(&self, name: &str) -> Result<Option<i32>, ()> {
        let sent = self.0.get(name);
        sent.map(|sent| {
            let number = sent.as_i64().ok_or(())?;
            i32::try_from(number).map_err(|_| ())
        })
        .transpose()
    }
}

/// The channels `sent` lists, each once; `None` when it isn't a list of texts.
pub(super) fn channels_in(sent: &Value) -> Option<Vec<String>> {
    let mut channels: Vec<String> = Vec::new();
    for channel in sent.as_array()? {
        let channel = channel.as_str()?;
        if !channels.iter().any(|known| known == channel) {
            channels.push(channel.to_string());
        }
    }
    Some(channels)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub guild_id: &'a str,
    pub enabled: bool,
    pub alert_channel_id: Option<&'a str>,
    pub split_mode: &'a str,
    pub archive_mode: &'a str,
    pub analysis_period_days: i32,
    pub overload_msg_per_hour: i32,
    pub overload_unique_users: i32,
    pub underused_msg_per_day: i32,
    pub underused_unique_users: i32,
    pub dead_msg_per_week: i32,
    pub excluded_channel_ids: &'a [String],
    pub archive_category_id: Option<&'a str>,
    pub split_name_template: &'a str,
    pub weekly_digest_enabled: bool,
    pub weekly_digest_day: i32,
    pub created_at: String,
    pub updated_at: String,
}

pub fn settings_as_json(settings: &settings::Model) -> ShownSettings<'_> {
    ShownSettings {
        guild_id: &settings.guild_id,
        enabled: settings.enabled,
        alert_channel_id: settings.alert_channel_id.as_deref(),
        split_mode: &settings.split_mode,
        archive_mode: &settings.archive_mode,
        analysis_period_days: settings.analysis_period_days,
        overload_msg_per_hour: settings.overload_msg_per_hour,
        overload_unique_users: settings.overload_unique_users,
        underused_msg_per_day: settings.underused_msg_per_day,
        underused_unique_users: settings.underused_unique_users,
        dead_msg_per_week: settings.dead_msg_per_week,
        excluded_channel_ids: settings.excluded_channel_ids.as_deref().unwrap_or_default(),
        archive_category_id: settings.archive_category_id.as_deref(),
        split_name_template: &settings.split_name_template,
        weekly_digest_enabled: settings.weekly_digest_enabled,
        weekly_digest_day: settings.weekly_digest_day,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAlert<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub channel_name: Option<&'a str>,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub status: &'a str,
    pub avg_msg_per_hour: f64,
    pub avg_msg_per_day: f64,
    pub unique_users_avg: f64,
    pub peak_hour: Option<i32>,
    pub analysis_period: i32,
    pub confidence: i32,
    pub reason: Option<&'a str>,
    pub details: Option<&'a Value>,
    pub merge_target_channel_id: Option<&'a str>,
    pub merge_target_channel_name: Option<&'a str>,
    pub result_channel_id: Option<&'a str>,
    pub resolved_by: Option<&'a str>,
    pub resolved_at: Option<String>,
    pub resolved_note: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn alert_shown(alert: &alert::Model) -> ShownAlert<'_> {
    ShownAlert {
        id: &alert.id,
        guild_id: &alert.guild_id,
        channel_id: &alert.channel_id,
        channel_name: alert.channel_name.as_deref(),
        kind: alert.kind.db_value(),
        status: alert.status.db_value(),
        avg_msg_per_hour: alert.avg_msg_per_hour,
        avg_msg_per_day: alert.avg_msg_per_day,
        unique_users_avg: alert.unique_users_avg,
        peak_hour: alert.peak_hour,
        analysis_period: alert.analysis_period,
        confidence: alert.confidence,
        reason: alert.reason.as_deref(),
        details: alert.details.as_ref(),
        merge_target_channel_id: alert.merge_target_channel_id.as_deref(),
        merge_target_channel_name: alert.merge_target_channel_name.as_deref(),
        result_channel_id: alert.result_channel_id.as_deref(),
        resolved_by: alert.resolved_by.as_deref(),
        resolved_at: alert.resolved_at.as_ref().map(iso_date),
        resolved_note: alert.resolved_note.as_deref(),
        created_at: iso_date(&alert.created_at),
        updated_at: iso_date(&alert.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownArchive<'a> {
    pub channel_id: &'a str,
    pub channel_name: &'a str,
    pub archived_at: String,
}

pub(super) fn archive_shown(archived: &archive::Model) -> ShownArchive<'_> {
    ShownArchive {
        channel_id: &archived.channel_id,
        channel_name: &archived.channel_name,
        archived_at: iso_date(&archived.archived_at),
    }
}
