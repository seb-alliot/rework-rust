//! What a filled series of the fishing book gives: `/rpg/fish-rewards/{id}/save`, and
//! `PUT /api/dashboard/guilds/{guild_id}/economy/fish/rewards/{tier}`
//! (`guild::economy::fish_book_rewards::write`).
use runique::prelude::{serde_json::Value, *};

use base::common::{
    web::sent_values::{clamped, text},
    writing::format::is_discord_id,
};
use entities_games::rpg_fish_book_reward::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, WordsOrNull},
    describe,
};

const MOST_REWARD: i32 = 1_000_000;
const MOST_CLAN_POINTS: i32 = 100_000;

#[form(
    schema = rpg_fish_book_reward,
    fields = [
        coin_reward, xp_reward, clan_points, item_name, role_id, title_id
    ]
)]
pub struct FishBookReward;

impl PageForm for FishBookReward {
    const NAME: &'static str = "book_reward_details";
    const FIELDS: &'static [Field] = &[
        ("coinReward", Number),
        ("xpReward", Number),
        ("clanPoints", Number),
        ("itemName", WordsOrNull),
        ("titleId", WordsOrNull),
        ("roleId", WordsOrNull),
    ];
}

impl RuniqueForm for FishBookReward {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl FishBookReward {
    /// What `sent` says of a reward. The route checks what it names.
    pub fn read(sent: &Value) -> ActiveModel {
        let filled = |name: &str| {
            let value = Some(text(sent.get(name))).filter(|value| !value.is_empty());
            value.map(str::to_string)
        };
        ActiveModel {
            coin_reward: Set(clamped(sent.get("coinReward"), 0..=MOST_REWARD, 0)),
            xp_reward: Set(clamped(sent.get("xpReward"), 0..=MOST_REWARD, 0)),
            clan_points: Set(clamped(sent.get("clanPoints"), 0..=MOST_CLAN_POINTS, 0)),
            item_name: Set(filled("itemName")),
            role_id: Set(filled("roleId").filter(|id| is_discord_id(id))),
            title_id: Set(filled("titleId")),
            ..Default::default()
        }
    }
}
