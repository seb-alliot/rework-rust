//! What is told of the end of a season: to the server, and to each clan that won.
use runique::{prelude::*, translation::Lang};

use super::{bettors::Rewarded, leaders::Results};
use crate::settings::ShownSettings;
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Embed, Message},
    server_content::channels::to_write_in,
};
use base_writing::{
    format::{grouped_number, iso_date},
    sent_values::cut_text,
};
use entities_community_life::clan;

const TO_EVERYONE: u32 = 0x00f5_9e0b;
const TO_THE_WINNERS: u32 = 0x0010_b981;
const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];
/// The most a field of an embed holds.
const LONGEST_FIELD: usize = 1024;

pub(super) struct Told<'a> {
    pub guild_id: &'a str,
    pub ended: i32,
    pub next: i32,
    pub settings: &'a ShownSettings<'a>,
    pub results: &'a Results,
    pub laureates: &'a [Rewarded],
    pub lang: &'a Lang,
}

impl Told<'_> {
    /// The bot's text `key`, each `{name}` replaced.
    fn text(&self, key: &str, params: &[(&str, &str)]) -> String {
        let text = self.lang.get(&format!("bot.x3_clan_{key}")).to_string();
        params.iter().fold(text, |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }

    fn number(&self, number: i64) -> String {
        grouped_number(number, self.lang.code())
    }

    fn names(&self, clans: &[&clan::Model]) -> String {
        let names: Vec<String> = clans
            .iter()
            .map(|clan| format!("**{}**", clan.name))
            .collect();
        names.join(&self.text("and", &[]))
    }

    fn leaders_of(&self, clan: &clan::Model) -> Option<(String, i64, usize)> {
        let first = self.results.leaders.get(&clan.id)?;
        let mentions: Vec<String> = first.user_ids.iter().map(|id| format!("<@{id}>")).collect();
        Some((mentions.join(", "), first.points, first.user_ids.len()))
    }

    fn victory(&self, winners: &[&clan::Model]) -> String {
        let names = self.names(winners);
        let points = self.number(self.results.best());
        let key = if winners.len() > 1 {
            "season_end_winners_tie"
        } else {
            "season_end_winner"
        };
        let mut told = self.text(key, &[("names", &names), ("xp", &points)]);
        let next = ToString::to_string(&self.next);
        told.push_str(&self.text("season_end_perks", &[("season", &next)]));
        if self.settings.clan_reward_xp_boost {
            let rate = (self.settings.clan_reward_xp_boost_rate - 1.0) * 100.0;
            let rate = ToString::to_string(&(rate.round() as i64));
            told.push_str(&self.text("season_end_perk_xp", &[("rate", &rate)]));
        }
        if self.settings.clan_reward_giveaway {
            told.push_str(&self.text("season_end_perk_giveaway", &[]));
        }
        let leaders: Vec<String> = winners
            .iter()
            .filter_map(|clan| {
                let (mentions, points, _) = self.leaders_of(clan)?;
                let points = self.number(points);
                Some(format!("• {} : {mentions} ({points} XP)", clan.name))
            })
            .collect();
        if !leaders.is_empty() {
            told.push_str(&self.text("season_end_leaders", &[]));
            told.push_str(&leaders.join("\n"));
        }
        told
    }

    /// What the laureate got. The part that repaid a debt is told apart: the
    /// ranking won't show it.
    fn prize(&self, one: &Rewarded) -> String {
        let paid = one.credited + one.debt_repaid;
        let promised = one.laureate.reward;
        let repaid = self.number(one.debt_repaid);
        let prize = if one.credited > 0 {
            let capped = if paid < promised {
                let promised = self.number(promised);
                format!(
                    " {}",
                    self.text("laureate_capped", &[("reward", &promised)])
                )
            } else {
                String::new()
            };
            let repaid = if one.debt_repaid > 0 {
                format!(" {}", self.text("laureate_repaid", &[("amount", &repaid)]))
            } else {
                String::new()
            };
            let amount = self.number(one.credited);
            let params = [
                ("amount", amount.as_str()),
                ("capped", &capped),
                ("repaid", &repaid),
            ];
            self.text("laureate_prize", &params)
        } else if one.debt_repaid > 0 {
            self.text("laureate_all_debt", &[("amount", &repaid)])
        } else if promised <= 0 {
            return String::new();
        } else if one.member_id.is_some() {
            self.text("laureate_unpaid_no_clan", &[])
        } else {
            self.text("laureate_unpaid_absent", &[])
        };
        format!(" - {prize}")
    }

    fn laureate(&self, one: &Rewarded) -> String {
        let medal = MEDALS.get(one.laureate.rank - 1).unwrap_or(&"•");
        let account = one.member_id.as_ref().unwrap_or(&one.laureate.user_id);
        let net_gain = one.laureate.net_gain;
        let sign = if net_gain >= 0 { "+" } else { "" };
        let gain = format!("{sign}{}", self.number(net_gain));
        let wins = ToString::to_string(&one.wins);
        let prize = self.prize(one);
        let params = [("gain", gain.as_str()), ("wins", &wins), ("prize", &prize)];
        let line = self.text("laureate_line", &params);
        format!("{medal} <@{account}> · {line}")
    }

    fn to_everyone(&self, winners: &[&clan::Model]) -> Embed {
        let season = ToString::to_string(&self.ended);
        let season = [("season", season.as_str())];
        let title = if winners.len() > 1 {
            "season_end_title_tie"
        } else {
            "season_end_title"
        };
        let description = if winners.is_empty() {
            self.text("season_end_no_xp", &season)
        } else {
            self.victory(winners)
        };
        let mut fields = Vec::new();
        if !self.laureates.is_empty() {
            let lines: Vec<String> = self
                .laureates
                .iter()
                .map(|one| self.laureate(one))
                .collect();
            let lines = lines.join("\n");
            let lines = cut_text(&lines, LONGEST_FIELD).to_string();
            fields.push((self.text("laureates_title", &[]), lines, false));
        }
        Embed {
            title: self.text(title, &season),
            description: Some(description),
            color: TO_EVERYONE,
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        }
    }

    fn to_winners(&self, clan: &clan::Model, winners: &[&clan::Model]) -> Embed {
        let is_tie = winners.len() > 1;
        let (season, next) = (
            ToString::to_string(&self.ended),
            ToString::to_string(&self.next),
        );
        let (title, mut description) = if is_tie {
            let others = winners.iter().copied().filter(|other| other.id != clan.id);
            let others = self.names(&others.collect::<Vec<_>>());
            let points = self.number(self.results.best());
            let params = [
                ("season", season.as_str()),
                ("others", &others),
                ("xp", &points),
            ];
            ("local_title_tie", self.text("local_desc_tie", &params))
        } else {
            let params = [("season", season.as_str())];
            ("local_title", self.text("local_desc", &params))
        };
        description.push_str(&self.text("local_rewards", &[("season", &next)]));
        if let Some((mentions, points, count)) = self.leaders_of(clan) {
            let label = if count > 1 {
                "local_chiefs_many"
            } else {
                "local_chiefs_one"
            };
            let label = self.text(label, &[]);
            let points = format!("{} XP", self.number(points));
            let params = [
                ("label", label.as_str()),
                ("mentions", &mentions),
                ("xp", &points),
            ];
            description.push_str(&self.text("local_chief_greeting", &params));
        }
        Embed {
            title: self.text(title, &[("clan", &clan.name)]),
            description: Some(description),
            color: TO_THE_WINNERS,
            timestamp: iso_date(&now()),
            ..Embed::default()
        }
    }

    /// Posts in a channel of the server; one that is gone or closed to the bot is
    /// passed over.
    async fn post_in(&self, channel_id: &str, embed: Embed) {
        let guild_id = self.guild_id;
        let posted = match to_write_in(guild_id, channel_id).await {
            Ok(Some(_)) => messages::post(channel_id, &Message::embed(embed)).await,
            Ok(None) => return,
            Err(error) => Err(error),
        };
        if let Err(error) = posted {
            tracing::warn!(%error, guild_id, channel_id, "fin de saison des clans non annoncée");
        }
    }
}

pub(super) async fn post(told: &Told<'_>) {
    let winners = told.results.winners();
    if let Some(channel_id) = told.settings.clan_announcement_channel_id {
        told.post_in(channel_id, told.to_everyone(&winners)).await;
    }
    for clan in &winners {
        if let Some(channel_id) = &clan.general_channel_id {
            told.post_in(channel_id, told.to_winners(clan, &winners))
                .await;
        }
    }
}
