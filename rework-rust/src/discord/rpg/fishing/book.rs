//! The book: every species by rarity, those never caught without their name, and what each
//! tier gives.
use super::{
    cast_button,
    texts::{FishTexts, InShort, square},
};
use base_discord::requests::messages::{Embed, components::Component};
use base_writing::sent_values::length;
use discord_game_screens::{FittedList, GameIcons, Panel, Rpg, Screen, Seat, View, icons::colors};
use guild_adventures::fishing::{Angler, COMPLETE, FishBook, Tier};
use guild_economy::fishing::fish::ShownFish;
use guild_progression::{players::Playing, refusals::Stopped};

/// Discord counts the texts of a message together: five full rarities must fit in it.
const LONGEST_RARITY: usize = 520;

pub struct FishBookScreen;

impl Screen for FishBookScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let mut book = FishBook::read(seat).await?;
        // A tier may have been finished before it had a reward.
        let payouts = book.pay(seat).await?;
        let angler = seat.player().await?;

        let species = book.species();
        let known = species.iter().filter(|fish| fish.caught > 0).count();
        let (known, total) = (known.to_string(), species.len().to_string());
        let caught = book.total_caught().to_string();
        let counts = [
            ("discovered", known.as_str()),
            ("total", total.as_str()),
            ("caught", caught.as_str()),
        ];
        let tiers = book.tiers();
        // They come by rarity already.
        let rarities = species.chunk_by(|one, other| one.rarity == other.rarity);
        let mut fields: Vec<(String, String, bool)> = rarities
            .map(|fish| rarity_field(seat, &book, &tiers, fish))
            .collect();
        if let Some(whole) = tiers.iter().find(|tier| tier.name == COMPLETE) {
            let name = seat.said("rpg_fishbook_tier_complete");
            let name = format!("🏆 {name} · {}/{}", whole.caught, whole.total);
            fields.push((name, seat.reward_line(&book, COMPLETE), false));
        }
        fields.extend(payouts.iter().map(|payout| seat.paid(payout)));

        let mut buttons = Vec::with_capacity(2);
        if angler.casts_again_at().is_none() {
            buttons.push(cast_button(seat));
        }
        buttons.push(Rpg::home_button(seat));
        let embed = Embed {
            title: seat.said("rpg_fishbook_title"),
            description: Some(seat.said_with("rpg_fishbook_desc", &counts)),
            color: colors::WILD,
            fields,
            ..Embed::default()
        };
        Ok(View::of_embeds(vec![embed]).with_rows([Component::buttons(buttons)]))
    }
}

/// The species of a rarity, never empty.
fn rarity_field(
    seat: &Seat<'_>,
    book: &FishBook,
    tiers: &[Tier],
    fish: &[ShownFish<'_>],
) -> (String, String, bool) {
    let rarity = fish.first().map_or("", |fish| fish.rarity);
    let mut name = format!("{} {}", square(rarity), seat.rarity_name(rarity));
    let mut footer = String::new();
    // A rarity the game doesn't have has no tier.
    if let Some(tier) = tiers.iter().find(|tier| tier.name == rarity) {
        name.push_str(&format!(" · {}/{}", tier.caught, tier.total));
        footer = format!("\n{}", seat.reward_line(book, rarity));
    }
    let lines: Vec<String> = fish
        .iter()
        .map(|fish| {
            if fish.caught > 0 {
                format!("{} **{}** ×{}", fish.emoji, fish.name, fish.caught)
            } else {
                format!("❔ {}", seat.said("rpg_fishbook_unknown"))
            }
        })
        .collect();
    let longest = LONGEST_RARITY.saturating_sub(length(&footer));
    let lines = lines.fitted("\n", longest, |hidden| {
        seat.said_with(
            "rpg_itembook_detail_more",
            &[("count", &hidden.to_string())],
        )
    });
    (name, format!("{lines}{footer}"), true)
}

trait BookTexts {
    /// What a tier gives, and whether it was paid.
    fn reward_line(&self, book: &FishBook, tier: &str) -> String;
}

impl BookTexts for Seat<'_> {
    fn reward_line(&self, book: &FishBook, tier: &str) -> String {
        let status = if book.is_claimed(tier) {
            let claimed = self.said("rpg_fishbook_reward_claimed");
            format!("{} {claimed}", self.emojis.icon("success"))
        } else {
            format!("🎁 {}", self.said("rpg_fishbook_reward_pending"))
        };
        let rewards = book.rewards();
        let reward = rewards.iter().find(|reward| reward.tier == tier);
        let reward = reward.map_or_else(
            || self.said("rpg_fishbook_no_reward"),
            |reward| reward.in_short().written(self),
        );
        format!("-# {status} : {reward}")
    }
}
