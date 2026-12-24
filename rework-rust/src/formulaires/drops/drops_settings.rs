//! `PUT /api/dashboard/guilds/{guild_id}/drops`: the settings all the drops
//! share (`guild::drops::settings_changes::write`). `dropClaimRules` goes as
//! JSON, and the route adds the rules in place to those sent; `dropsEnabled`
//! goes to the bot.
use runique::prelude::*;

use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = guild,
    fields = [
        drop_channel_id, drop_mention_role_id, drop_mention_jackpot_only, drop_lifetime_minutes,
        drop_delete_after_minutes, drop_jackpot_enabled, drop_jackpot_chance,
        drop_jackpot_multiplier, drop_claim_rules
    ]
)]
pub struct DropsSettings;

impl DropsSettings {
    pub const NAME: &'static str = "drops";
}

#[async_trait]
impl RuniqueForm for DropsSettings {
    /// What is left empty stays as it is.
    fn customize(form: &mut Forms) {
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    /// Nothing is refused: a number is brought back to one that is allowed.
    async fn clean_field(&mut self, name: &str) -> bool {
        let number = || self.cleaned::<i32>(name);
        let one_of = |allowed: [i32; 3], usual: i32| {
            number().map(|sent| {
                allowed
                    .into_iter()
                    .find(|one| *one == sent)
                    .unwrap_or(usual)
            })
        };
        let kept = match name {
            "drop_lifetime_minutes" => number().map(|minutes| minutes.clamp(5, 1440)),
            // 0: the message stays.
            "drop_delete_after_minutes" => number().map(|minutes| minutes.clamp(0, 1440)),
            "drop_jackpot_chance" => one_of([10, 20, 50], 20),
            "drop_jackpot_multiplier" => one_of([3, 5, 10], 5),
            _ => None,
        };
        if let Some(kept) = kept {
            self.add_value(name, &kept.to_string());
        }
        true
    }
}
