//! `/prestige`: the card of a member, the rankings, and leaving the global one.
use runique::prelude::*;

use super::{panel, refuse};
use base_database::ranked_settings;
use base_discord::{
    requests::messages::Message,
    server_content::{emojis::Emojis, server},
};
use base_writing::format::grouped_number;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        panels::{PINK, PRIMARY, WARNING},
        progress_bar::progress_bar,
    },
    sending::calls::CommandCall,
};
use entities_progression::ranked_member::Entity;
use guild_core::network::data_server_of;
use guild_prestige::{global_ranking, leaderboard, member_sheet::Sheet, overview};

const MOST_SHOWN: usize = 10;
const BAR_SIZE: usize = 10;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call, "b5_guild_only").await;
    };
    let db = &call.engine.db;
    let path = call.path();
    let data_id = data_server_of(db, guild_id, Entity).await;
    // The global ranking is about the other servers too: it is shown without the module.
    if path != ["global"] {
        let settings = ranked_settings::settings(db, &data_id).await?;
        if !settings.is_some_and(|settings| settings.enabled) {
            return refuse(call, "b5_prestige_disabled").await;
        }
    }
    call.answer_later().await?;

    let emojis = Emojis::of_discord().await;
    let asked = Asked {
        call,
        guild_id,
        data_id: &data_id,
        emojis: &emojis,
    };
    let shown = match path[..] {
        ["top"] => asked.points().await?,
        ["streaks"] => asked.streaks().await?,
        ["global"] => asked.global().await?,
        ["global-optout"] => asked.shown_in_global().await?,
        _ => asked.card().await?,
    };
    call.edit_answer(&shown).await
}

/// As the TypeScript bot writes it, whatever the language.
fn points(number: impl Into<i64>) -> String {
    grouped_number(number.into(), "fr")
}

fn fire(flames: u8) -> String {
    "🔥".repeat(usize::from(Ord::max(1, flames)))
}

struct Asked<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    /// The server whose data it uses.
    data_id: &'a str,
    emojis: &'a Emojis,
}

impl Asked<'_> {
    fn said(&self, name: &str) -> String {
        said(self.call.lang, name)
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, name, values)
    }

    async fn card(&self) -> Result<Message, Failed> {
        let target = self.call.member("membre");
        let user = target.map_or(&self.call.user, |target| target.user);
        let user_id = user.id.to_string();
        let sheet = Sheet::read(&self.call.engine.db, self.data_id, &user_id).await?;
        let member = sheet.profile(self.guild_id, &user_id);

        let percent = member.percent.to_string();
        let next = match member.next_tier {
            Some(next) => self.said_with(
                "b5_prestige_card_next_value",
                &[
                    ("tier", next.name.as_str()),
                    ("rp", &member.rp_remaining.to_string()),
                    ("percent", &percent),
                ],
            ),
            None => self.said("b5_prestige_card_apex"),
        };
        let best = member.best_streak.to_string();
        let (sign, streak) = if member.streak_alive {
            let days = member.streak_days.to_string();
            let values = [("days", days.as_str()), ("best", best.as_str())];
            let streak = self.said_with("b5_prestige_card_streak_value", &values);
            (fire(member.streak_flames), streak)
        } else {
            let streak = self.said_with("b5_prestige_card_streak_dead", &[("best", &best)]);
            ("💤".to_string(), streak)
        };
        let rank = self.said_with(
            "b5_prestige_card_rank_value",
            &[
                ("rank", &member.rank.to_string()),
                ("total", &member.total_ranked.to_string()),
            ],
        );
        let peak = format!("{} ({} RP)", member.peak_tier.name, points(member.peak_rp));
        let mut lines = vec![
            format!(
                "## {} - {}",
                member.tier.name,
                self.said_with("b5_prestige_card_rp", &[("rp", &points(member.rp))]),
            ),
            format!(
                "{} `{percent}%`",
                progress_bar(self.emojis, member.percent as f64, BAR_SIZE)
            ),
            String::new(),
            format!("**{}** · {next}", self.said("b5_prestige_card_next")),
            format!("**{}** · {rank}", self.said("b5_prestige_card_rank")),
            format!(
                "**{}** · {sign} {streak}",
                self.said("b5_prestige_card_streak")
            ),
            format!("**{}** · {peak}", self.said("b5_prestige_card_peak")),
        ];
        if member.streak_freezes > 0 {
            let count = member.streak_freezes.to_string();
            let left = self.said_with("b5_prestige_card_freezes", &[("count", &count)]);
            lines.push(format!("-# 🧊 {left}"));
        }

        let name = user.global_name.as_deref().unwrap_or(&user.name);
        let title = self.said_with("b5_prestige_card_title", &[("user", name)]);
        let color = u32::from_str_radix(member.tier.color.trim_start_matches('#'), 16);
        Ok(panel(
            self.emojis,
            color.unwrap_or(PRIMARY),
            format!("{} {title}", self.emojis.draw(":trophy:")),
            lines.join("\n"),
        ))
    }

    async fn server_name(&self) -> String {
        let found = server::server(self.guild_id).await;
        let found = found
            .ok()
            .and_then(|server| Some((*server).as_ref()?.name.clone()));
        found.unwrap_or_else(|| "-".to_string())
    }

    /// `lines` under their title, or what is said when there are none.
    fn ranking(&self, color: u32, title: String, lines: &[String], nobody: &str) -> Message {
        let body = if lines.is_empty() {
            self.said(nobody)
        } else {
            lines.join("\n")
        };
        panel(self.emojis, color, title, body)
    }

    async fn points(&self) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let best = leaderboard::best(db, self.data_id, 0, MOST_SHOWN as u64).await?;
        let nobody_named = HashMap::new();
        let lines: Vec<String> = best
            .lines(&nobody_named)
            .iter()
            .map(|member| {
                let member = &member.line;
                self.said_with(
                    "b5_prestige_top_line",
                    &[
                        ("rank", &member.rank.to_string()),
                        ("user", member.user_id),
                        ("rp", &points(member.rp)),
                        ("tier", &member.tier.name),
                    ],
                )
            })
            .collect();
        let name = self.server_name().await;
        let title = self.said_with("b5_prestige_top_title", &[("guild", &name)]);
        let title = format!("{} {title}", self.emojis.draw(":trophy:"));
        Ok(self.ranking(PRIMARY, title, &lines, "b5_prestige_top_empty"))
    }

    async fn streaks(&self) -> Result<Message, Failed> {
        let streaks = overview::longest_streaks(&self.call.engine.db, self.data_id).await?;
        let lines: Vec<String> = streaks
            .iter()
            .map(|(user_id, days, best, _)| {
                self.said_with(
                    "b5_prestige_streaks_line",
                    &[
                        ("flames", &fire(leaderboard::flames(*days))),
                        ("days", &days.to_string()),
                        ("user", user_id),
                        ("best", &best.to_string()),
                    ],
                )
            })
            .collect();
        let name = self.server_name().await;
        let title = self.said_with("b5_prestige_streaks_title", &[("guild", &name)]);
        let title = format!("🔥 {title}");
        Ok(self.ranking(WARNING, title, &lines, "b5_prestige_streaks_empty"))
    }

    async fn global(&self) -> Result<Message, Failed> {
        let members = global_ranking::first(&self.call.engine, MOST_SHOWN).await?;
        let lines: Vec<String> = members
            .iter()
            .map(|member| {
                self.said_with(
                    "b5_prestige_global_line",
                    &[
                        ("rank", &member.rank.to_string()),
                        ("user", &member.user_id),
                        ("rp", &points(member.rp)),
                        ("tier", &member.tier.name),
                        ("guilds", &member.guilds.to_string()),
                    ],
                )
            })
            .collect();
        let title = format!("🌍 {}", self.said("b5_prestige_global_title"));
        Ok(self.ranking(PINK, title, &lines, "b5_prestige_global_empty"))
    }

    async fn shown_in_global(&self) -> Result<Message, Failed> {
        let is_shown = self.call.boolean("visible").unwrap_or(true);
        let user_id = &self.call.user_id;
        global_ranking::show(&self.call.engine, self.guild_id, user_id, is_shown).await?;
        let done = if is_shown {
            "b5_prestige_optout_on"
        } else {
            "b5_prestige_optout_off"
        };
        let check = self.emojis.draw(":success:");
        Ok(Message::text(format!("{check} {}", self.said(done))))
    }
}
