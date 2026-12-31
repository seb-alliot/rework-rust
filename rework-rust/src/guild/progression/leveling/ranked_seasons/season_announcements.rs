//! What is said in the channel of a season as it opens, before it ends and as it ends, worded as the
//! preview of the page (`packages/shared/src/seasons/announcement.ts`). One that can't be
//! said goes to the log and holds nothing back.
use runique::{prelude::*, translation::Lang};

use super::{
    season_closing::planned::Planned,
    season_rewards::{Prize, RANKS, TIERS},
    season_standings::SeasonLine,
};
use base_discord::{
    requests::messages::{self, Embed, Message},
    server_content::channels,
};
use base_writing::format::grouped_number;
use entities_progression::leveling_season as season;
use guild_core::language;

const COLOR: u32 = 0x58_65_F2;
/// The members named at the top.
const PODIUM: usize = 3;

pub(super) async fn tell_start(db: &ADb, guild_id: &str, season: &season::Model) {
    let Some(channel_id) = season.announce_channel_id.as_deref() else {
        return;
    };
    let words = Words(language::spoken_on(db, guild_id).await);
    let end = format!("<t:{}:D>", season.end_date.and_utc().timestamp());
    let mut lines = vec![words.filled("start_body", &[("date", &end)])];

    let rewards = RANKS.stored(season.rewards.as_ref());
    let top_role = season.top_role_id.as_deref().map(role);
    if !rewards.is_empty() || top_role.is_some() {
        lines.extend(words.heading("rewards_heading"));
        lines.extend(top_role.map(|role| words.filled("top_role_line", &[("role", &role)])));
        lines.extend(
            rewards
                .iter()
                .map(|prize| format!("#{} · {}", prize.from, words.prize(prize))),
        );
    }
    let tiers = TIERS.stored(season.tiers.as_ref());
    if !tiers.is_empty() {
        lines.extend(words.heading("tiers_heading"));
        lines.extend(tiers.iter().map(|prize| {
            let xp = words.number(prize.from);
            words.filled("tier_line", &[("xp", &xp), ("reward", &words.prize(prize))])
        }));
    }
    let title = words.title("start_title", season);
    post(guild_id, channel_id, title, &lines).await;
}

/// Said when the season is about to end, with who comes `first` so far.
pub async fn tell_reminder(db: &ADb, guild_id: &str, season: &season::Model, first: &[SeasonLine]) {
    let Some(channel_id) = season.announce_channel_id.as_deref() else {
        return;
    };
    let words = Words(language::spoken_on(db, guild_id).await);
    let end = format!("<t:{}:R>", season.end_date.and_utc().timestamp());
    let mut lines = vec![words.filled("reminder_body", &[("date", &end)])];
    if !first.is_empty() {
        lines.push(String::new());
        lines.extend(words.podium(first));
    }
    let title = words.title("reminder_title", season);
    post(guild_id, channel_id, title, &lines).await;
}

/// `given` is what the ranks earned; the members who reached a tier, often many, are only
/// counted, as `(XP, members)`.
pub(super) async fn tell_end(
    db: &ADb,
    guild_id: &str,
    season: &season::Model,
    standings: &[SeasonLine],
    given: &[Planned],
    reached: &[(i64, usize)],
) {
    let Some(channel_id) = season.announce_channel_id.as_deref() else {
        return;
    };
    let words = Words(language::spoken_on(db, guild_id).await);
    let title = words.title("end_title", season);
    if standings.is_empty() {
        let nobody = words.filled("end_empty", &[]);
        return post(guild_id, channel_id, title, &[nobody]).await;
    }
    let mut lines = words.podium(standings);
    if !given.is_empty() {
        lines.extend(words.heading("rewards_given_heading"));
        lines.extend(given.iter().map(|gift| {
            let reward = words.reward(gift.role_id.as_deref(), gift.coins);
            format!("{} · {reward}", member(&gift.user_id))
        }));
    }
    if !reached.is_empty() {
        lines.extend(words.heading("tiers_heading"));
        lines.extend(reached.iter().map(|(xp, members)| {
            let (xp, members) = (words.number(*xp), members.to_string());
            words.filled("tier_reached_line", &[("xp", &xp), ("count", &members)])
        }));
    }
    post(guild_id, channel_id, title, &lines).await;
}

async fn post(guild_id: &str, channel_id: &str, title: String, lines: &[String]) {
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            tracing::warn!(
                guild_id,
                channel_id,
                "salon des saisons introuvable ou fermé"
            );
            return;
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon des saisons illisible");
            return;
        }
    }
    let message = Message::embed(Embed {
        title,
        description: Some(lines.join("\n")),
        color: COLOR,
        ..Embed::default()
    });
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "saison non annoncée");
    }
}

fn member(user_id: &str) -> String {
    format!("<@{user_id}>")
}

fn role(role_id: &str) -> String {
    format!("<@&{role_id}>")
}

/// The bot's texts about a season, in the language of the server.
struct Words(Lang);

impl Words {
    /// The text `key`, each `{hole}` filled at once: a name may hold braces too.
    fn filled(&self, key: &str, holes: &[(&str, &str)]) -> String {
        let template = self.0.get(&format!("bot.b2_season_{key}"));
        let mut text = String::with_capacity(template.len());
        let mut left: &str = &template;
        while let Some((before, after)) = left.split_once('{') {
            text.push_str(before);
            let found = after.split_once('}').and_then(|(name, rest)| {
                let hole = holes.iter().find(|(hole, _)| *hole == name)?;
                Some((hole.1, rest))
            });
            match found {
                Some((value, rest)) => {
                    text.push_str(value);
                    left = rest;
                }
                None => {
                    text.push('{');
                    left = after;
                }
            }
        }
        text.push_str(left);
        text
    }

    fn title(&self, key: &str, season: &season::Model) -> String {
        let number = season.number.to_string();
        self.filled(key, &[("number", &number), ("name", &season.name)])
    }

    /// The first members, one a line.
    fn podium(&self, standings: &[SeasonLine]) -> Vec<String> {
        let first = standings.iter().take(PODIUM);
        let line = |line: &SeasonLine| {
            let (rank, xp) = (line.rank.to_string(), self.number(line.xp.into()));
            let user = member(&line.user_id);
            self.filled("end_line", &[("rank", &rank), ("user", &user), ("xp", &xp)])
        };
        first.map(line).collect()
    }

    /// After an empty line.
    fn heading(&self, key: &str) -> [String; 2] {
        [String::new(), format!("**{}**", self.filled(key, &[]))]
    }

    fn number(&self, number: i64) -> String {
        grouped_number(number, self.0.code())
    }

    fn prize(&self, prize: &Prize) -> String {
        self.reward(prize.role_id.as_deref(), prize.coins)
    }

    /// The role, the coins, or both.
    fn reward(&self, role_id: Option<&str>, coins: i64) -> String {
        let coins =
            (coins > 0).then(|| self.filled("reward_coins", &[("coins", &self.number(coins))]));
        let parts = role_id.map(role).into_iter().chain(coins);
        parts.collect::<Vec<_>>().join(" + ")
    }
}
