//! What the moderation did over the last whole week or month: the sanctions by kind and by
//! source, and the reports. The server chooses which of the two with its transparency.
// Bot: modTransparencyService.ts, `buildRecapEmbed`; modTransparencyPolicy.ts,
// `classifySanctionSource`.
use runique::{
    chrono::{Datelike, TimeDelta, TimeZone},
    prelude::*,
    translation::Lang,
};

use base_database::db::{now, read_column};
use base_discord::{requests::messages::Embed, server_content::server};
use base_scheduling::{calendar::instant_of, time_zones::zone_of, written_dates};
use base_writing::format::iso_date;
use entities_protection::{member_report as report, mod_transparency_config as transparency};
use entities_sanctions::sanction::{self, SanctionType};
use entities_servers::guild;
use guild_core::network::{data_server, data_server_of};
use guild_moderation::bot_texts::said;

const BLUE: u32 = 0x58_65_f2;
const MOST_SANCTIONS: u64 = 20_000;

/// The kind, who gave it, and why.
type Given = (SanctionType, String, String);

pub async fn of_server(db: &ADb, guild_id: &str, lang: Lang) -> Result<Embed, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let (frequency, zone) = tokio::try_join!(
        read_column::<transparency::Entity, String>(
            db,
            transparency::Column::RecapFrequency,
            (transparency::Column::GuildId, &data_id),
        ),
        read_column::<guild::Entity, String>(
            db,
            guild::Column::Timezone,
            (guild::Column::Id, guild_id),
        ),
    )?;
    let is_monthly = frequency.as_deref() == Some("monthly");
    let zone = zone_of(zone.as_deref());
    let today = zone.from_utc_datetime(&now()).date_naive();
    let (first, last) = covered(is_monthly, today);
    let start = instant_of(zone, first, 0);
    let end = instant_of(zone, last + TimeDelta::days(1), 0);

    let sanctions_id = data_server_of(db, guild_id, sanction::Entity).await;
    let reports_id = data_server_of(db, guild_id, report::Entity).await;
    let reports_id = reports_id.as_str();
    let decided = |status: &'static str| {
        search!(report::Entity =>
            GuildId eq reports_id, Status eq status,
            HandledAt gte start, HandledAt lt end)
        .count(db)
    };
    let (given, received, accepted, refused) = tokio::try_join!(
        search!(sanction::Entity =>
            GuildId eq sanctions_id, CreatedAt gte start, CreatedAt lt end)
        .into_select()
        .select_only()
        .columns([
            sanction::Column::Kind,
            sanction::Column::ModeratorUserId,
            sanction::Column::Reason,
        ])
        .limit(MOST_SANCTIONS)
        .into_tuple::<Given>()
        .all(db),
        search!(report::Entity =>
            GuildId eq reports_id, CreatedAt gte start, CreatedAt lt end)
        .count(db),
        decided("RESOLVED"),
        decided("DISMISSED"),
    )?;

    // Discord out of reach costs the name below, and all pass for given by hand.
    let bot_id = server::bot_id().await.unwrap_or_default();
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let kinds = given.iter().map(|(kind, ..)| kind.db_value());
    let sources = given
        .iter()
        .map(|(_, moderator, reason)| source(*moderator == bot_id, reason));
    let text = |key: &str, values: &[(&str, &str)]| said(lang, &format!("mtr_{key}"), values);
    let period = if is_monthly { "monthly" } else { "weekly" };
    let period = text(&format!("period_{period}"), &[]);
    let range = [
        ("start", written_dates::day(first, lang.code())),
        ("end", written_dates::day(last, lang.code())),
    ];
    let range = range.each_ref().map(|(name, day)| (*name, day.as_str()));
    let counts = [
        ("received", received.to_string()),
        ("accepted", accepted.to_string()),
        ("refused", refused.to_string()),
    ];
    let counts = counts
        .each_ref()
        .map(|(name, count)| (*name, count.as_str()));
    let count = given.len().to_string();
    Ok(Embed {
        title: text("recap_title", &[("period", &period)]),
        description: Some(text("recap_range", &range)),
        color: BLUE,
        fields: vec![
            (
                text("field_sanctions", &[("count", &count)]),
                counted(kinds, "type", lang),
                true,
            ),
            (
                text("field_sources", &[]),
                counted(sources, "src", lang),
                true,
            ),
            (
                text("field_reports", &[]),
                text("reports_line", &counts),
                false,
            ),
        ],
        footer: server.map(|server| server.name.clone()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    })
}

/// The seven days before today, or the month that ended last: the first day and the last.
fn covered(is_monthly: bool, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let before = |day: NaiveDate, days: u32| day - TimeDelta::days(i64::from(days));
    if is_monthly {
        let last = before(today, today.day());
        (before(last, last.day0()), last)
    } else {
        (before(today, 7), before(today, 1))
    }
}

/// A line for each name, the most frequent first; `family` tells which texts name them.
fn counted<'a>(names: impl Iterator<Item = &'a str>, family: &str, lang: Lang) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for name in names {
        match counts.iter_mut().find(|(known, _)| *known == name) {
            Some((_, count)) => *count += 1,
            None => counts.push((name, 1)),
        }
    }
    if counts.is_empty() {
        return said(lang, "mtr_none", &[]);
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let lines = counts.iter().map(|(name, count)| {
        let name = said(lang, &format!("mtr_{family}_{name}"), &[]);
        format!("**{count}** · {name}")
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Who gave a sanction. The record doesn't say it: what the bot gave is told apart by the
/// words of its reason.
fn source(is_by_bot: bool, reason: &str) -> &'static str {
    const BY_WORDS: [(&str, &[&str]); 5] = [
        ("AI", &["[aegisai]"]),
        ("ANTISPAM", &["anti-spam", "antispam"]),
        ("AUTOMOD", &["automod"]),
        (
            "ANTISCAM",
            &[
                "honeypot", "arnaque", "scam", "phishing", "vision", "code qr",
            ],
        ),
        (
            "ANTIRAID",
            &["raid", "compte discord de moins", "tag d'un autre serveur"],
        ),
    ];

    if !is_by_bot {
        return "MANUAL";
    }
    let reason = reason.to_lowercase();
    let mut known = BY_WORDS.iter();
    let found = known.find(|(_, words)| words.iter().any(|word| reason.contains(word)));
    found.map_or("OTHER", |(source, _)| *source)
}
