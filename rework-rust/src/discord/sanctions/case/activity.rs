//! What the member does on the server, in their case, next to the others.
// Bot: memberCaseService.ts, `buildActivityContainer` and `buildMemberCasePanel`.
use runique::{
    chrono::{TimeDelta, Utc},
    prelude::*,
};
use sea_query::Func;

use super::{
    Section,
    frame::{foot, head},
    read::Case,
    summary::voice_time,
};
use crate::ink::{Ink, relative};
use base_bot::told::analytics::{MemberDay, MemberFigures, MemberStats, member_stats_picture};
use base_database::data_server::data_server;
use base_discord::{
    requests::{attached_files::AttachedFile, messages::components::Component},
    rights::reach::by_height,
};
use base_writing::sent_values::shortened;
use entities_measures::member_daily_stat as day;
use entities_servers::member_profile as profile;

const COLOR: u32 = 0xff_b703;
/// Today included, as the texts say.
const DAYS: i64 = 14;
const PICTURE: &str = "activity_stats.png";
const MOST_ROLES: usize = 20;
const LONGEST_ROLES: usize = 900;
const BAR: u8 = 8;

/// What the rest of the case doesn't tell.
struct Lately {
    days: Vec<MemberDay>,
    /// Those of the members of the server, bots left out.
    usual_messages: f64,
    usual_voice_seconds: f64,
}

/// The section, and its picture when the bot could draw it.
pub async fn drawn(db: &ADb, case: &Case) -> (Component, Option<AttachedFile>) {
    let lately = Lately::read(db, case).await;
    let lately = lately.inspect_err(|error| {
        tracing::error!(%error, user_id = case.user_id, "activité du casier illisible");
    });
    let Ok(lately) = lately else {
        return (section(case, None, false), None);
    };
    let active_days = lately.days.len();
    let compared = compared(case, &lately);
    let picture = picture(case, lately.days).await;
    let picture = picture.inspect_err(|error| {
        tracing::error!(error, "graphique d'activité du casier non dessiné");
    });
    let picture = picture.ok().map(|content| AttachedFile {
        name: PICTURE.to_string(),
        content: content.into(),
    });
    let section = section(case, Some((active_days, compared)), picture.is_some());
    (section, picture)
}

impl Lately {
    async fn read(db: &ADb, case: &Case) -> Result<Self, DbErr> {
        let first = Utc::now().date_naive() - TimeDelta::days(DAYS - 1);
        let first = first.format("%Y-%m-%d").to_string();
        let days = search!(day::Entity =>
            GuildId eq case.guild_id.as_str(), UserId eq case.user_id.as_str(),
            DateKey gte first, asc DateKey)
        .into_select()
        .select_only()
        .columns([
            day::Column::DateKey,
            day::Column::MessagesCount,
            day::Column::VoiceMinutes,
        ])
        .into_tuple::<(String, i32, i32)>()
        .all(db);
        let data_id = data_server(db, &case.guild_id).await;
        let (messages, voice) = {
            // Here only: its methods would hide those of columns.
            use sea_query::ExprTrait;
            let average = |column| Expr::expr(Func::avg(column)).cast_as("double precision");
            (
                average(Expr::col(profile::Column::MessageCount)),
                average(Expr::col(profile::Column::VoiceTimeSeconds)),
            )
        };
        let usual = search!(profile::Entity => GuildId eq data_id.as_str(), IsBot eq false)
            .into_select()
            .select_only()
            .expr_as(messages, "messages")
            .expr_as(voice, "voice")
            .into_tuple::<(Option<f64>, Option<f64>)>()
            .one(db);
        let (days, usual) = tokio::try_join!(days, usual)?;
        let (messages, voice) = usual.unwrap_or_default();
        let days = days.into_iter().map(|(date, messages, voice)| MemberDay {
            date,
            messages,
            voice,
        });
        Ok(Self {
            days: days.collect(),
            usual_messages: messages.unwrap_or(0.0),
            usual_voice_seconds: voice.unwrap_or(0.0),
        })
    }
}

async fn picture(case: &Case, daily: Vec<MemberDay>) -> Result<Vec<u8>, String> {
    let username = case.username();
    let asked = MemberStats {
        guild_id: &case.guild_id,
        username: &username,
        period_days: DAYS,
        stats: MemberFigures {
            total_messages: daily.iter().map(|day| i64::from(day.messages)).sum(),
            total_voice: daily.iter().map(|day| i64::from(day.voice)).sum(),
            active_days: daily.len(),
            peak_day_messages: daily.iter().map(|day| day.messages).max().unwrap_or(0),
        },
        daily,
        locale: case.ink.lang.code(),
    };
    member_stats_picture(&asked).await
}

/// `lately`: on how many days they came, then how they compare to the others.
fn section(case: &Case, lately: Option<(usize, String)>, has_picture: bool) -> Component {
    let ink = &case.ink;
    let mut parts = head(case, Section::Activity, false);
    let days = lately.as_ref().map(|(days, _)| *days);
    parts.push(Component::text(figures(case, days)));
    if let Some((_, compared)) = lately {
        parts.push(Component::separator(true));
        parts.push(Component::text(compared));
    }
    parts.push(Component::separator(true));
    parts.push(Component::text(last_seen(case)));

    let roles = roles(case);
    let shown = &roles[..roles.len().min(MOST_ROLES)];
    let list = if shown.is_empty() {
        ink.say("y4_memberCase_none", &[])
    } else {
        shortened(&shown.join(" "), LONGEST_ROLES)
    };
    let (crown, count) = (ink.icon("crown"), roles.len().to_string());
    let values = [
        ("emoji", crown.as_str()),
        ("count", &count),
        ("list", &list),
    ];
    parts.push(Component::separator(true));
    parts.push(Component::text(
        ink.say("y4_memberCase_roles_title", &values),
    ));

    if has_picture {
        parts.push(Component::separator(true));
        parts.push(Component::gallery([format!("attachment://{PICTURE}")]));
    }
    parts.extend(foot(case, Section::Activity));
    Component::container(Some(COLOR), parts)
}

fn figures(case: &Case, active_days: Option<usize>) -> String {
    let (ink, profile) = (&case.ink, case.profile.as_ref());
    let figure = |emoji: &str, text: &str, name: &str, value: &str| {
        format!("{} {}", ink.icon(emoji), ink.say(text, &[(name, value)]))
    };
    let count = |emoji: &str, text: &str, count: &str| figure(emoji, text, "count", count);
    let messages = profile.map_or(0, |profile| profile.message_count);
    let talks = profile.map_or(0, |profile| profile.voice_session_count);
    let mut figures = vec![
        count(
            "messages",
            "y4_memberCase_kpi_messages",
            &messages.to_string(),
        ),
        figure(
            "voice",
            "y4_memberCase_kpi_voice",
            "time",
            &voice_time(case),
        ),
        count("calendar", "y4_memberCase_kpi_sessions", &talks.to_string()),
    ];
    if let Some(days) = active_days {
        figures.push(count("fire", "y4_memberCase_kpi_days", &days.to_string()));
    }
    figures.join(" · ")
}

fn compared(case: &Case, lately: &Lately) -> String {
    let (ink, profile) = (&case.ink, case.profile.as_ref());
    let line = |emoji: &str, text: &str, own: i32, usual: f64| {
        let bar = bar(ink, f64::from(own), usual);
        format!("{} {}", ink.icon(emoji), ink.say(text, &[("bar", &bar)]))
    };
    let messages = profile.map_or(0, |profile| profile.message_count);
    let voice = profile.map_or(0, |profile| profile.voice_time_seconds);
    [
        ink.say("y4_memberCase_compared", &[("emoji", &ink.icon("stats"))]),
        line(
            "messages",
            "y4_memberCase_cmp_messages",
            messages,
            lately.usual_messages,
        ),
        line(
            "voice",
            "y4_memberCase_cmp_voice",
            voice,
            lately.usual_voice_seconds,
        ),
    ]
    .join("\n")
}

/// Half full for who does as much as the others, full from twice as much.
fn bar(ink: &Ink, own: f64, usual: f64) -> String {
    let ratio = own / usual.max(1.0);
    let filled = (ratio / 2.0).clamp(0.0, 1.0) * f64::from(BAR);
    let bar: String = (0..BAR)
        .map(|place| {
            let state = if f64::from(place) < filled.round() {
                "Full"
            } else {
                "Empty"
            };
            let side = match place {
                0 => 'L',
                last if last == BAR - 1 => 'R',
                _ => 'M',
            };
            ink.icon(&format!("bar{state}{side}"))
        })
        .collect();
    let label = if (0.95..=1.05).contains(&ratio) {
        ink.say("y4_memberCase_bar_avg", &[])
    } else {
        let ratio = format!("{ratio:.1}");
        ink.say("y4_memberCase_bar_ratio", &[("ratio", &ratio)])
    };
    format!("{bar} *{label}*")
}

fn last_seen(case: &Case) -> String {
    let (ink, profile) = (&case.ink, case.profile.as_ref());
    let none = || ink.say("y4_memberCase_none", &[]);
    let written = profile.and_then(|profile| profile.last_message_at);
    let written = written.map_or_else(none, relative);
    let place = profile.and_then(|profile| profile.last_message_channel_id.as_deref());
    let place = place.map_or_else(String::new, |channel| {
        ink.say("y4_memberCase_in_channel", &[("id", channel)])
    });
    let values = [("when", written.as_str()), ("where", &place)];
    let written = ink.say("y4_memberCase_last_message", &values);

    let spoken = profile.and_then(|profile| profile.voice_last_joined_at);
    let spoken = spoken.map_or_else(|| ink.say("y4_memberCase_perm_unknown", &[]), relative);
    let place = profile.and_then(|profile| profile.voice_last_channel_id.as_deref());
    let place = place.map_or_else(none, |channel| format!("<#{channel}>"));
    let values = [("when", spoken.as_str()), ("channel", &place)];
    let spoken = ink.say("y4_memberCase_last_voice", &values);
    let (letter, voice) = (ink.icon("messages"), ink.icon("voice"));
    format!("{letter} {written}\n{voice} {spoken}")
}

/// The highest first; those known at the last visit for who left.
fn roles(case: &Case) -> Vec<String> {
    let mention = |id: &str| format!("<@&{id}>");
    if let (Some(server), Some(member)) = (&*case.server, &case.member) {
        let roles = server.roles_of(member);
        let mut roles: Vec<_> = roles.filter(|role| !server.is_everyone(role)).collect();
        roles.sort_by(|a, b| by_height(b, a));
        return roles.iter().map(|role| mention(&role.id)).collect();
    }
    let kept = case.profile.as_ref();
    let kept = kept.and_then(|profile| profile.roles_snapshot.as_ref());
    kept.into_iter().flatten().map(|id| mention(id)).collect()
}
