//! What each kind of widget shows.
use runique::{prelude::*, utils::aliases::ADb};

use super::Shown;
use base_discord_people::present_members::known_members;
use base_writing::{format::grouped_number, html::escaped};
use entities_measures::guild_daily_stat as day;
use entities_progression::member_level as level;
use guild_core::network::data_server;

const MOST_MEMBERS: u64 = 5;
/// The lowest bar still shows.
const LOWEST_BAR: f64 = 6.0;
/// Their pictures aren't shown.
const PICTURE: u16 = 64;

impl Shown<'_> {
    fn number(&self, number: impl Into<i64>) -> String {
        grouped_number(number.into(), self.lang.code())
    }

    fn figure(&self, number: impl Into<i64>, label: &str) -> String {
        let label = self.lang.get(&format!("bot.embed_widget_{label}"));
        format!(
            "<div class=\"stat\"><span class=\"val\">{}</span>\
             <span class=\"lbl\">{label}</span></div>",
            self.number(number)
        )
    }

    fn empty(&self, name: &str) -> String {
        let said = self.lang.get(&format!("bot.embed_widget_{name}"));
        format!("<p class=\"empty\">{said}</p>")
    }
}

/// How many members the server has, how many are there, write or are active.
pub(super) async fn figures(db: &ADb, shown: &Shown<'_>) -> Result<String, DbErr> {
    let latest = search!(day::Entity => GuildId eq shown.guild_id, desc DateKey)
        .first(db)
        .await?;
    let counted = |of: fn(&day::Model) -> i32| i64::from(latest.as_ref().map_or(0, of));
    let members = shown
        .server
        .and_then(|server| server.member_count)
        .unwrap_or_else(|| counted(|day| day.total_members));
    Ok(format!(
        "<div class=\"grid\">{}{}{}{}</div>",
        shown.figure(members, "members"),
        shown.figure(counted(|day| day.online_members), "online"),
        shown.figure(counted(|day| day.messages_count), "messages_today"),
        shown.figure(counted(|day| day.active_members), "active"),
    ))
}

/// The messages of the last `days` days, a bar for each.
pub(super) async fn messages(db: &ADb, shown: &Shown<'_>, days: u64) -> Result<String, DbErr> {
    let mut counts = search!(day::Entity => GuildId eq shown.guild_id, desc DateKey)
        .into_select()
        .select_only()
        .columns([day::Column::DateKey, day::Column::MessagesCount])
        .limit(days)
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?;
    counts.reverse();
    let total: i64 = counts.iter().map(|(_, count)| i64::from(*count)).sum();
    let most = counts.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let most = f64::from(Ord::max(1, most));
    let bars: String = if counts.is_empty() {
        shown.empty("no_data")
    } else {
        counts
            .iter()
            .map(|(date, count)| {
                let height = (f64::from(*count) / most * 100.0).round().max(LOWEST_BAR);
                format!(
                    "<div class=\"bar-wrap\" title=\"{} : {count}\">\
                     <div class=\"bar\" style=\"height:{height}%\"></div></div>",
                    escaped(date)
                )
            })
            .collect()
    };
    let lang = shown.lang;
    let total = lang
        .get("bot.embed_widget_messages_total")
        .replace("{count}", &shown.number(total));
    let period = lang
        .get("bot.embed_widget_period")
        .replace("{days}", &days.to_string());
    Ok(format!(
        "<div class=\"summary\"><span>{total}</span><span class=\"muted\">{period}</span></div>
        <div class=\"chart\">{bars}</div>"
    ))
}

/// The members with the most experience.
pub(super) async fn leaderboard(db: &ADb, shown: &Shown<'_>) -> Result<String, DbErr> {
    let data_id = data_server(db, shown.guild_id).await;
    let first = search!(level::Entity => GuildId eq data_id, desc Xp)
        .into_select()
        .select_only()
        .columns([
            level::Column::UserId,
            level::Column::Level,
            level::Column::Xp,
        ])
        .limit(MOST_MEMBERS)
        .into_tuple::<(String, i32, i32)>()
        .all(db)
        .await?;
    if first.is_empty() {
        let said = shown.empty("no_leaderboard");
        return Ok(format!("<div class=\"list\">{said}</div>"));
    }
    let user_ids: Vec<&str> = first.iter().map(|(user_id, ..)| user_id.as_str()).collect();
    let known = known_members(db, shown.guild_id, &user_ids, PICTURE).await?;
    let rows: String = first
        .iter()
        .zip(1..)
        .map(|((user_id, level, xp), rank)| {
            // Someone who left is only told by their identifier.
            let who = known.get(user_id);
            let name = who.and_then(|who| who.shown_here().or(who.account_here()));
            let climbed = shown
                .lang
                .get("bot.embed_widget_level")
                .replace("{level}", &level.to_string())
                .replace("{xp}", &shown.number(*xp));
            format!(
                "<div class=\"row\"><span class=\"rank\">#{rank}</span>\
                 <span class=\"name\">{}</span><span class=\"meta\">{climbed}</span></div>",
                escaped(name.unwrap_or(user_id))
            )
        })
        .collect();
    Ok(format!("<div class=\"list\">{rows}</div>"))
}
