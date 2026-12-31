//! The teams of a raid, as its announcement and its screens write them (`rpgRaidPanel.ts`).
use runique::translation::Lang;

use base_writing::format::grouped_number;
use discord_game_screens::{FittedList, lists::LONGEST_FIELD};
use discord_shared::language::said_with;
use entities_games::rpg_raid_team::Model as Team;
use guild_rpg::chance::js_numbers::rounded;

const GAUGE: usize = 14;

/// What a team still has to bring down.
pub struct Progress {
    bar: String,
    remaining: String,
    total: String,
}

impl Progress {
    /// The values of the texts that show it, then those of `more`.
    pub fn with<'a>(&'a self, more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
        let own = [
            ("bar", self.bar.as_str()),
            ("remaining", self.remaining.as_str()),
            ("total", self.total.as_str()),
        ];
        own.into_iter().chain(more.iter().copied()).collect()
    }
}

pub trait Progressing {
    fn progress(&self, lang: Lang) -> Progress;
}

impl Progressing for Team {
    // Bot: the numbers of the raid were written as in French, whatever the language.
    fn progress(&self, lang: Lang) -> Progress {
        let share = f64::from(self.remaining_health) / f64::from(Ord::max(1, self.total_health));
        let filled = rounded(share.clamp(0.0, 1.0) * GAUGE as f64) as usize;
        let number = |health: i32| grouped_number(health.into(), lang.code());
        Progress {
            bar: format!("{}{}", "█".repeat(filled), "░".repeat(GAUGE - filled)),
            remaining: number(self.remaining_health),
            total: number(self.total_health),
        }
    }
}

pub trait NamedTeams {
    /// As many of them as `longest` characters hold, and how many are left out.
    fn named(&self, between: &str, longest: usize, lang: Lang) -> String;
}

impl NamedTeams for [String] {
    fn named(&self, between: &str, longest: usize, lang: Lang) -> String {
        self.fitted(between, longest, |count| {
            said_with(
                lang,
                "rpg_raid_teams_more",
                &[("count", &count.to_string())],
            )
        })
    }
}

/// The field of the teams, a line for each; `None` before the first one strikes.
pub fn field_of(teams: &[Team], lang: Lang) -> Option<String> {
    let lines = teams.iter().map(|team| {
        let name = [("name", team.team_name.as_str())];
        if team.remaining_health <= 0 {
            return said_with(lang, "rpg_raid_team_defeated", &name);
        }
        let progress = team.progress(lang);
        said_with(lang, "rpg_raid_team_line", &progress.with(&name))
    });
    let lines: Vec<String> = lines.collect();
    (!lines.is_empty()).then(|| lines.named("\n", LONGEST_FIELD, lang))
}
