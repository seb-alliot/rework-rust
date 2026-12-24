//! `PUT /api/dashboard/guilds/{guild_id}/drops/{kind}`: the settings of one
//! kind of drop (`guild::drops::settings_changes::write_kind`). The page sends a
//! group for each mode (`activity`, `first`, `race`, `window`): the route gives
//! every column its value.
use runique::prelude::*;

use crate::{entities::drop_config, formulaires::shared::leave_labels_to_page};

/// Each number of its own, and its limits.
const NUMBERS: [(&str, i32, i32); 5] = [
    ("interval_minutes", 5, 10_080),
    ("activity_min_messages", 0, 50),
    ("activity_window_minutes", 5, 120),
    ("race_winner_count", 2, 50),
    ("window_duration_minutes", 5, 1440),
];
/// The least and the most a drop of each mode gives.
const AMOUNTS: [(&str, &str); 3] = [
    ("first_min_amount", "first_max_amount"),
    ("race_min_amount", "race_max_amount"),
    ("window_min_amount", "window_max_amount"),
];
const HIGHEST_AMOUNT: i32 = 1_000_000;

#[form(
    schema = drop_config,
    fields = [
        enabled, items, channel_id, interval_minutes, activity_min_messages,
        activity_window_minutes, first_enabled, first_min_amount, first_max_amount,
        race_enabled, race_winner_count, race_min_amount, race_max_amount, window_enabled,
        window_duration_minutes, window_min_amount, window_max_amount
    ]
)]
pub struct DropKindSettings;

impl DropKindSettings {
    pub const NAME: &'static str = "drop_kind";
}

#[async_trait]
impl RuniqueForm for DropKindSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }

    /// Nothing is refused: a number is brought back within its limits.
    async fn clean_field(&mut self, name: &str) -> bool {
        let limits = NUMBERS.into_iter().find(|(number, ..)| *number == name);
        if let Some((_, least, most)) = limits
            && let Some(number) = self.cleaned::<i32>(name)
        {
            self.add_value(name, &number.clamp(least, most).to_string());
        }
        true
    }

    /// Written the wrong way round, the least and the most are put in order.
    async fn clean(&mut self) -> Result<(), StrMap> {
        for (least, most) in AMOUNTS {
            let amounts = [least, most].map(|name| {
                let amount = self.cleaned::<i32>(name).unwrap_or_default();
                Ord::clamp(amount, 1, HIGHEST_AMOUNT)
            });
            self.add_value(least, &Ord::min(amounts[0], amounts[1]).to_string())
                .add_value(most, &Ord::max(amounts[0], amounts[1]).to_string());
        }
        Ok(())
    }
}
