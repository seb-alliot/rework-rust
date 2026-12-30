//! A report written and sent: when its day comes, by `discord_analytics`, or at once by
//! `POST /analytics/reports/{id}/test`.
use runique::chrono::{Datelike, TimeZone, Utc};
use runique::{
    prelude::{serde_json::json, *},
    translation::{Lang, t},
};

use super::{
    Column, Entity, ScheduleInPath,
    figures::{Activity, Compared, Ranked, Reader, Work, work_of_bot},
    not_found,
};
use crate::{
    Asked, enter_to_configure,
    formulaires::ReportSchedule,
    reading::periods::{Range, key, moved},
    rounded,
};
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message},
    server_content::server::{self, Server},
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::format::{grouped_number, iso_date};
use entities_measures::analytics_report_schedule::Model;
use guild_core::{access::Own, language::spoken_on};
use guild_members::member_file::member_profile::reading_zone;

const COLOR: u32 = 0x63_66_F1;
const DAYS_LISTED: usize = 5;
const MOST_MEMBERS_TOLD: usize = 10;
const MONTHLY: &str = "monthly";

type Field = (String, String, bool);

/// The words of the report, in the language of the server.
struct Words(Lang);

impl Words {
    fn get(&self, key: &str) -> String {
        self.0.get(&format!("bot.anr_{key}")).into_owned()
    }

    fn with(&self, key: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.get(key), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }

    fn is_french(&self) -> bool {
        self.0.code() == "fr"
    }

    fn count(&self, number: i64) -> String {
        grouped_number(number, self.0.code())
    }

    /// One digit after the point at most.
    fn decimal(&self, number: f64) -> String {
        let tenths = rounded(number.abs() * 10.0) as i64;
        let sign = if number < 0.0 && tenths > 0 { "-" } else { "" };
        let whole = self.count(tenths / 10);
        match tenths % 10 {
            0 => format!("{sign}{whole}"),
            digit => {
                let point = if self.is_french() { ',' } else { '.' };
                format!("{sign}{whole}{point}{digit}")
            }
        }
    }

    fn change(&self, compared: &Compared) -> String {
        let (now, before) = (compared.value as f64, compared.previous as f64);
        if compared.previous == 0 {
            return if compared.value == 0 {
                "=".to_string()
            } else {
                self.get("new")
            };
        }
        let percent = (now - before) / before * 100.0;
        if percent.abs() < 0.5 {
            return "=".to_string();
        }
        let arrow = if percent > 0.0 { "▲ +" } else { "▼ " };
        format!("{arrow}{} %", self.decimal(percent))
    }

    fn duration(&self, seconds: Option<f64>) -> String {
        match seconds {
            None => "—".to_string(),
            Some(seconds) if seconds < 60.0 => format!("{} s", rounded(seconds)),
            Some(seconds) if seconds < 3600.0 => format!("{} min", rounded(seconds / 60.0)),
            Some(seconds) => format!("{} h", self.decimal(seconds / 3600.0)),
        }
    }

    fn figure(&self, name: &str, shown: &str, compared: &Compared) -> Field {
        let value = format!("**{shown}** · {}", self.change(compared));
        (self.get(name), value, true)
    }

    fn work(&self, work: &Work) -> Option<Field> {
        let lines: Vec<String> = [
            ("work_spam", work.spam),
            ("work_aegis", work.aegis),
            ("work_sanctions", work.sanctions),
            ("work_tickets", work.tickets),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(key, count)| {
            let count = self.count(i64::try_from(count).unwrap_or(i64::MAX));
            format!("• {}", self.with(key, &[("n", &count)]))
        })
        .collect();
        (!lines.is_empty()).then(|| (self.get("work_title"), lines.join("\n"), false))
    }

    fn overview(&self, activity: &Activity) -> [Field; 4] {
        let kpis = &activity.kpis;
        let hours = rounded(kpis.voice_minutes.value as f64 / 60.0) as i64;
        let net = kpis.net_joins.value;
        let sign = if net > 0 { "+" } else { "" };
        let flow = self.with(
            "joins_leaves",
            &[
                ("joined", &self.count(kpis.joined)),
                ("left", &self.count(kpis.left)),
            ],
        );
        [
            self.figure(
                "metric_messages",
                &self.count(kpis.messages.value),
                &kpis.messages,
            ),
            self.figure(
                "metric_active",
                &self.count(kpis.active_members.value),
                &kpis.active_members,
            ),
            self.figure(
                "metric_voice",
                &format!("{} h", self.count(hours)),
                &kpis.voice_minutes,
            ),
            (
                self.get("metric_net_joins"),
                format!("**{sign}{}** ({flow})", self.count(net)),
                true,
            ),
        ]
    }

    fn ranking(&self, title: &str, items: &[Ranked], mark: &str) -> Option<Field> {
        let lines: Vec<String> = items
            .iter()
            .zip(1..)
            .map(|(item, rank)| {
                let named = if item.deleted {
                    self.get("deleted_channel")
                } else {
                    format!("<{mark}{}>", item.id)
                };
                format!("{rank}. {named} — {}", self.count(item.value))
            })
            .collect();
        (!lines.is_empty()).then(|| (self.get(title), lines.join("\n"), false))
    }

    fn unusual_days(&self, activity: &Activity) -> Option<Field> {
        let lines: Vec<String> = activity
            .anomalies
            .iter()
            .take(DAYS_LISTED)
            .map(|day| {
                let what = if day.metric == "messages" {
                    "metric_messages"
                } else {
                    "metric_voice"
                };
                let arrow = if day.direction == "up" { '▲' } else { '▼' };
                let driver = day
                    .driver
                    .as_ref()
                    .map_or_else(String::new, |driver| format!(" · <#{}>", driver.channel_id));
                format!(
                    "{arrow} {} — {} : {} (~{}){driver}",
                    day.date_key,
                    self.get(what),
                    self.count(day.value),
                    self.count(day.expected),
                )
            })
            .collect();
        (!lines.is_empty()).then(|| (self.get("anomalies"), lines.join("\n"), false))
    }
}

/// The seven days before today, or the month that ended last.
fn covered(is_monthly: bool, today: NaiveDate) -> Range {
    let (start, end) = if is_monthly {
        let end = moved(today, -i64::from(today.day()));
        (moved(end, 1 - i64::from(end.day())), end)
    } else {
        (moved(today, -7), moved(today, -1))
    };
    Range::asked(&Asked::from([
        ("startDate".to_string(), key(start)),
        ("endDate".to_string(), key(end)),
    ]))
}

/// The report of `schedule`, up to today.
async fn written(
    engine: &AEngine,
    server: &Server,
    schedule: &Model,
    words: &Words,
) -> Result<Embed, Failure> {
    let db = &engine.db;
    let guild_id = server.id();
    let zone = reading_zone(db, guild_id, "").await?;
    let today = zone.from_utc_datetime(&Utc::now().naive_utc()).date_naive();
    let is_monthly = schedule.frequency == MONTHLY;
    let range = covered(is_monthly, today);
    let kept = schedule.sections.as_deref().unwrap_or_default();
    let sections = ReportSchedule::sections_among(kept.iter().map(String::as_str));
    let wants = |name: &str| sections.iter().any(|section| section == name);
    let read = Reader {
        engine,
        guild_id,
        range: &range,
    };

    let mut fields: Vec<Field> = Vec::new();
    if wants("kotbo_work") {
        // The rest of the report is worth sending without it.
        match work_of_bot(db, guild_id, &range).await {
            Ok(work) => fields.extend(words.work(&work)),
            Err(error) => {
                tracing::warn!(?error, guild_id, "travail de Kotbo absent du rapport");
            }
        }
    }
    let activity = if wants("overview") || wants("anomalies") {
        Some(read.activity().await?)
    } else {
        None
    };
    if let Some(activity) = activity.as_ref().filter(|_| wants("overview")) {
        fields.extend(words.overview(activity));
    }
    if wants("top_members") {
        fields.extend(words.ranking("top_members", &read.top("members").await?, "@"));
    }
    if wants("top_channels") {
        fields.extend(words.ranking("top_channels", &read.top("channels").await?, "#"));
    }
    if let Some(activity) = activity.as_ref().filter(|_| wants("anomalies")) {
        fields.extend(words.unusual_days(activity));
    }
    if wants("moderation") {
        let sanctions = read.sanctions().await?;
        let compared = Compared {
            value: sanctions.total,
            previous: sanctions.previous_total,
        };
        fields.push(words.figure("metric_sanctions", &words.count(sanctions.total), &compared));
    }
    if wants("responses") {
        let waits = read.waits().await?;
        if waits.turns > 0 {
            let unanswered = waits.unanswered_rate.map_or_else(
                || "—".to_string(),
                |rate| format!("{} %", words.decimal(rate)),
            );
            let value = words.with(
                "responses_value",
                &[
                    ("median", &words.duration(waits.median_sec)),
                    ("unanswered", &unanswered),
                ],
            );
            fields.push((words.get("responses"), value, true));
        }
    }
    let url = format!("{}/analytics", SETTINGS.dashboard_url);
    // An empty name is refused: a space without width stands for it.
    let link = words.with("report_link", &[("url", &url)]);
    fields.push(("\u{200b}".to_string(), link, false));

    let title = if is_monthly {
        "report_title_month"
    } else {
        "report_title_week"
    };
    let dates = [("start", key(range.start)), ("end", key(range.end))];
    let dates = dates.each_ref().map(|(name, day)| (*name, day.as_str()));
    Ok(Embed {
        title: words.with(title, &[("guild", &server.name)]),
        description: Some(words.with("report_period", &dates)),
        color: COLOR,
        fields,
        timestamp: iso_date(&Utc::now().naive_utc()),
        ..Embed::default()
    })
}

/// Posts the report in its channel and to its members; whether anyone got it.
async fn sent(server: &Server, schedule: &Model, report: &Embed, words: &Words) -> bool {
    let guild_id = server.id();
    let silent = || Message::embed(report.clone()).notifying(Mentions::Closed);
    let mut is_sent = false;
    let channel = schedule.channel_id.as_deref();
    if let Some(channel) = channel.filter(|id| server.channel(id).is_some()) {
        match messages::post(channel, &silent()).await {
            Ok(_) => is_sent = true,
            Err(error) => tracing::warn!(%error, channel, "salon de rapport injoignable"),
        }
    }
    let origin = words
        .0
        .get("bot.y3_patch_sent_from")
        .replace("{server}", &server.name);
    let members = schedule.user_ids.as_deref().unwrap_or_default();
    for user_id in members.iter().take(MOST_MEMBERS_TOLD) {
        // Only who is still on the server reads its figures.
        let is_there = server::ask_member(guild_id, user_id).await;
        if matches!(is_there, Ok(Some(_))) {
            // Closed private messages aren't a failure of the report.
            is_sent |= messages::tell(user_id, silent(), &origin).await.is_ok();
        }
    }
    is_sent
}

/// Writes the report of `schedule` and sends it; whether anyone got it.
pub async fn deliver(engine: &AEngine, schedule: &Model) -> Result<bool, Failure> {
    let guild_id = schedule.guild_id.as_str();
    let server = server::server(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(false);
    };
    let words = Words(spoken_on(&engine.db, guild_id).await);
    let report = written(engine, server, schedule, &words).await?;
    Ok(sent(server, schedule, &report, &words).await)
}

/// `POST /analytics/reports/{id}/test`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ScheduleInPath { id }): Path<ScheduleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let schedule = Entity::find()
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(guild_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    if !deliver(&engine, &schedule).await? {
        let why = t("api.analytics_report_not_sent");
        return Err(Failure::refused(StatusCode::UNPROCESSABLE_ENTITY, &why));
    }
    Ok(Json(json!({ "ok": true })).into_response())
}
