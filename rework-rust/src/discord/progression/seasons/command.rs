//! `/seasons`: the seasons of the server, where its members stand in them, and what one of
//! them did in those over (`apps/bot/src/commands/community/seasons.ts`).
use runique::prelude::*;

use base_database::db::now;
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_writing::format::{grouped_number, rounded};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        lists::joined_within,
        panels::{DARK, PRIMARY, Panel, refusal},
        progress_bar::progress_bar,
        ranks::place,
    },
    sending::calls::CommandCall,
};
use entities_progression::leveling_season::{Model as Season, SeasonStatus};
use guild_leveling::ranked_seasons::{
    season_reading::{all_of, archived_members},
    season_standings::{SeasonLine, history_of, leaderboard, standing_of},
};

/// The dates and the amounts of XP are written the French way in both languages.
const FRENCH: &str = "fr";
/// Discord takes 4000 characters in a whole message.
const LONGEST: usize = 3500;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later().await?;
    let page = Page {
        call,
        guild_id,
        emojis: Emojis::of_discord().await,
    };
    let answer = match call.path().as_slice() {
        ["list"] => page.list().await?,
        ["current"] => page.current().await?,
        ["leaderboard"] => page.leaderboard().await?,
        ["history"] => page.history().await?,
        _ => return Ok(()),
    };
    call.edit_answer(&answer).await
}

fn day(date: NaiveDateTime) -> String {
    date.format("%d/%m/%Y").to_string()
}

struct Page<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    emojis: Emojis,
}

impl Page<'_> {
    /// `name`: the end of the name of the text.
    fn word(&self, name: &str) -> String {
        said(self.call.lang, &format!("c4_seasons_{name}"))
    }

    fn worded(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("c4_seasons_{name}"), values)
    }

    /// The panel of `texts`, each under a line. The emojis are drawn in all of them.
    fn panel(&self, title: &str, texts: &[String], footer: String) -> Message {
        let parts = texts.iter().flat_map(|text| {
            let text = Component::text(self.emojis.draw(text));
            [Component::separator(true), text]
        });
        self.drawn(PRIMARY, title, parts.collect(), footer)
    }

    /// Said instead of the seasons, when there are none.
    fn nothing(&self, title: &str, why: &str) -> Message {
        let text = self.emojis.draw(&format!(":info: {}", self.word(why)));
        let parts = vec![Component::text(text)];
        self.drawn(DARK, title, parts, self.word("title"))
    }

    fn drawn(&self, color: u32, title: &str, parts: Vec<Component>, footer: String) -> Message {
        let panel = Panel {
            color,
            title: format!("{} {title}", self.emojis.draw(":trophy:")),
            picture: None,
            parts,
            footer,
        };
        panel.drawn(&self.emojis)
    }

    async fn list(&self) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let seasons = all_of(db, self.guild_id).await?;
        if seasons.is_empty() {
            return Ok(self.nothing(&self.word("title"), "none"));
        }
        let ranked = archived_members(db, &seasons).await?;
        let lines = seasons.iter().map(|season| {
            let (icon, status) = match season.status {
                SeasonStatus::Active => (":online:", "status_active"),
                SeasonStatus::Upcoming => (":idle:", "status_upcoming"),
                SeasonStatus::Ended => (":offline:", "status_ended"),
            };
            let members = ranked.get(&season.id).copied().unwrap_or(0);
            let members = if members > 0 {
                let count = members.to_string();
                format!(" · {}", self.worded("participants", &[("count", &count)]))
            } else {
                String::new()
            };
            format!(
                "{icon} **{}** · {}\n:dot: {} → {} · {}{members}",
                self.number_of(season),
                season.name,
                day(season.start_date),
                day(season.end_date),
                self.word(status)
            )
        });
        let lines: Vec<String> = lines.collect();
        let count = lines.len().to_string();
        let shown = joined_within(&lines, "\n\n", LONGEST, |left| format!("… +{left}"));
        let footer = self.worded("footer_count", &[("count", &count)]);
        Ok(self.panel(&self.word("title"), &[shown], footer))
    }

    fn number_of(&self, season: &Season) -> String {
        self.worded("number", &[("number", &season.number.to_string())])
    }

    async fn current(&self) -> Result<Message, Failed> {
        const SHOWN: u64 = 10;
        const LENGTH: usize = 8;

        let db = &self.call.engine.db;
        let seasons = all_of(db, self.guild_id).await?;
        let running = seasons
            .iter()
            .find(|season| season.status == SeasonStatus::Active);
        let Some(season) = running else {
            return Ok(self.nothing(&self.word("current_title"), "no_active"));
        };

        let (percent, days_left) = progress(season);
        let bar = progress_bar(&self.emojis, percent, LENGTH);
        let days_left = days_left.to_string();
        let mut texts = vec![
            [
                format!(
                    ":arrow: **{}** · {} → {}",
                    self.word("field_period"),
                    day(season.start_date),
                    day(season.end_date)
                ),
                format!(
                    ":arrow: **{}** · {bar} `{percent}%`",
                    self.word("field_progress")
                ),
                format!(
                    ":arrow: **{}** · {}",
                    self.word("field_time_left"),
                    self.worded("days_left", &[("days", &days_left)])
                ),
            ]
            .join("\n"),
        ];
        let first = leaderboard(db, self.guild_id, &season.id, SHOWN).await?;
        if !first.is_empty() {
            let title = self.word("field_ranking");
            texts.push(format!("**:level: {title}**\n{}", self.lines(&first)));
        }
        // Out of those shown, the member still sees where they are.
        let me = self.call.user_id.as_str();
        if !first.iter().any(|line| line.user_id == me) {
            let mine = standing_of(db, self.guild_id, season, me).await?;
            texts.push(match mine {
                Some((rank, xp)) => {
                    let (rank, xp) = (rank.to_string(), self.amount(xp));
                    let values = [("rank", rank.as_str()), ("xp", &xp)];
                    format!(":arrow: {}", self.worded("your_rank", &values))
                }
                None => format!(":info: {}", self.word("not_ranked")),
            });
        }
        let title = format!("{} · {}", self.number_of(season), season.name);
        Ok(self.panel(&title, &texts, self.word("title")))
    }

    async fn leaderboard(&self) -> Result<Message, Failed> {
        const SHOWN: u64 = 20;

        let db = &self.call.engine.db;
        let season_id = self.call.text("saison").unwrap_or_default();
        let first = leaderboard(db, self.guild_id, season_id, SHOWN).await?;
        if first.is_empty() {
            let title = self.word("leaderboard_none_title");
            let why = self.word("leaderboard_none_desc");
            return Ok(refusal(&self.emojis, &title, &why));
        }
        let count = first.len().to_string();
        let footer = self.worded("footer_participants", &[("count", &count)]);
        let title = self.word("leaderboard_title");
        Ok(self.panel(&title, &[self.lines(&first)], footer))
    }

    fn lines(&self, standings: &[SeasonLine]) -> String {
        let lines = standings.iter().map(|line| {
            let SeasonLine { user_id, level, .. } = line;
            let place = place(&self.emojis, line.rank);
            let xp = grouped_number(line.xp.into(), FRENCH);
            format!("{place} <@{user_id}> - Lvl **{level}** · **+{xp}** :xp:")
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    fn amount(&self, xp: i32) -> String {
        grouped_number(xp.into(), self.call.lang.code())
    }

    /// What a member did in the seasons over, from the latest.
    async fn history(&self) -> Result<Message, Failed> {
        const SHOWN: u64 = 10;

        let chosen = self.call.member("membre");
        let user = chosen.map_or(&self.call.user, |chosen| chosen.user);
        let user_id = user.id.to_string();
        let history = history_of(&self.call.engine.db, self.guild_id, &user_id, SHOWN).await?;
        let name = user.global_name.as_deref().unwrap_or(&user.name);
        let title = self.worded("history_title", &[("user", name)]);
        let Some(best) = history.iter().map(|ranked| ranked.rank).min() else {
            let text = self
                .emojis
                .draw(&format!(":info: {}", self.word("history_none")));
            let parts = vec![Component::separator(true), Component::text(text)];
            return Ok(self.drawn(DARK, &title, parts, self.word("title")));
        };
        let up_to = |rank: i32| {
            let good = history.iter().filter(|ranked| ranked.rank <= rank);
            good.count().to_string()
        };
        let (seasons, wins, podiums) = (history.len().to_string(), up_to(1), up_to(3));
        let counts = [
            ("seasons", seasons.as_str()),
            ("wins", &wins),
            ("podiums", &podiums),
        ];
        let summary = format!(
            ":arrow: {}\n:arrow: {}",
            self.worded("history_summary", &counts),
            self.worded("history_best", &[("rank", &best.to_string())])
        );
        let lines = history.iter().map(|ranked| {
            let (number, rank) = (ranked.number.to_string(), ranked.rank.to_string());
            let xp = self.amount(ranked.xp);
            let values = [
                ("number", number.as_str()),
                ("name", &ranked.name),
                ("rank", &rank),
                ("xp", &xp),
            ];
            let place = place(&self.emojis, ranked.rank.into());
            format!("{place} {}", self.worded("history_line", &values))
        });
        let lines = lines.collect::<Vec<_>>().join("\n");
        Ok(self.panel(&title, &[summary, lines], self.word("title")))
    }
}

/// How much of the season is behind, in percent, and the days left, a begun one counted.
fn progress(season: &Season) -> (f64, i64) {
    const A_DAY: f64 = 86_400.0;

    let now = now();
    let seconds = |from: NaiveDateTime, to: NaiveDateTime| (to - from).num_seconds() as f64;
    let total = seconds(season.start_date, season.end_date);
    let percent = if total > 0.0 {
        let behind = seconds(season.start_date, now) / total * 100.0;
        rounded(behind.clamp(0.0, 100.0))
    } else {
        100.0
    };
    let days_left = (seconds(now, season.end_date) / A_DAY).ceil().max(0.0);
    (percent, days_left as i64)
}
