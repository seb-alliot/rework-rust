//! What the catch and the book say alike.
use discord_game_screens::{GameIcons, Seat};
use guild_adventures::{
    fights::{first_victory::Prize, outcome::USUAL_ITEM},
    fishing::{COMPLETE, Payout},
};
use guild_economy::fishing::fish::ShownBookReward;
use guild_progression::players::Playing;

pub(super) trait FishTexts {
    /// A rarity in the language of the server; an unknown one as it is written.
    fn rarity_name(&self, rarity: &str) -> String;

    /// The field of a tier just paid.
    fn paid(&self, payout: &Payout) -> (String, String, bool);
}

impl FishTexts for Seat<'_> {
    fn rarity_name(&self, rarity: &str) -> String {
        match rarity {
            "COMMON" => self.said("rpg_fish_rarity_common"),
            "UNCOMMON" => self.said("rpg_fish_rarity_uncommon"),
            "RARE" => self.said("rpg_fish_rarity_rare"),
            "EPIC" => self.said("rpg_fish_rarity_epic"),
            "LEGENDARY" => self.said("rpg_fish_rarity_legendary"),
            _ => rarity.to_string(),
        }
    }

    fn paid(&self, payout: &Payout) -> (String, String, bool) {
        let done = if payout.tier == COMPLETE {
            self.said("rpg_fishbook_done_complete")
        } else {
            let rarity = self.rarity_name(payout.tier);
            self.said_with("rpg_fishbook_done_rarity", &[("rarity", &rarity)])
        };
        (done, payout.prize.in_short().written(self), false)
    }
}

/// The square of a rarity, white for one the game doesn't have.
pub(super) fn square(rarity: &str) -> &'static str {
    match rarity {
        "UNCOMMON" => "🟩",
        "RARE" => "🟦",
        "EPIC" => "🟪",
        "LEGENDARY" => "🟨",
        _ => "⬜",
    }
}

/// What a tier gives, promised or paid.
pub(super) struct BookReward<'a> {
    coins: i64,
    xp: i64,
    team_points: i64,
    item: Option<String>,
    title: Option<&'a str>,
    role_id: Option<&'a str>,
}

impl BookReward<'_> {
    /// In one line.
    pub(super) fn written(&self, seat: &Seat<'_>) -> String {
        let currency = &seat.settings().currency_emoji;
        let icon = |name: &str| seat.emojis.icon(name);
        let (coins, xp, points) = (self.coins, self.xp, self.team_points);
        let parts = [
            (coins > 0).then(|| format!("{currency} +{coins}")),
            (xp > 0).then(|| format!("{} +{xp} XP", icon("rpgXp"))),
            (points > 0).then(|| format!("{} +{points}", icon("rpgClan"))),
            self.item
                .as_ref()
                .map(|item| format!("{USUAL_ITEM} {item}")),
            self.title.map(|title| format!("🏅 {title}")),
            self.role_id.map(|role_id| format!("<@&{role_id}>")),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        if parts.is_empty() {
            seat.said("rpg_fishbook_no_reward")
        } else {
            parts.join(" · ")
        }
    }
}

pub(super) trait InShort {
    fn in_short(&self) -> BookReward<'_>;
}

impl InShort for ShownBookReward<'_> {
    fn in_short(&self) -> BookReward<'_> {
        BookReward {
            coins: i64::from(self.coin_reward),
            xp: i64::from(self.xp_reward),
            team_points: i64::from(self.clan_points),
            item: self.item_name.map(ToString::to_string),
            title: self.title_name,
            role_id: self.role_id,
        }
    }
}

impl InShort for Prize {
    fn in_short(&self) -> BookReward<'_> {
        let item = self.item.as_ref();
        BookReward {
            coins: self.coins,
            xp: self.xp,
            // What the team really got: nothing for a player without one.
            team_points: self.team.amount,
            item: item.map(|(emoji, name)| match emoji.as_str() {
                USUAL_ITEM => name.clone(),
                emoji => format!("{emoji} {name}"),
            }),
            title: self.title_name.as_deref(),
            role_id: self.role_id.as_deref(),
        }
    }
}
