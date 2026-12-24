//! The cards of the tabs of `AutoMod.svelte` that save `/automod`: the bot's
//! filters, Discord's, the security of the server and the exceptions. Each tab
//! is columns of cards, as the Svelte page lays them out. A filter turned off
//! by the switch of its card hides its settings.
mod bot_filters;
mod discord_filters;
mod hate_symbols;
mod server_security;
mod spam_filter;

use runique::prelude::*;

use page_settings_cards::{Card, Config, Field, Row, fields, number, shown_when};
use pages_core::dashboard::shared::forms::form_choices::Choice;

pub use bot_filters::bot;
pub use discord_filters::discord;
pub use server_security::{exceptions, security};

/// The cards of a tab, in columns, then those as wide as the page.
#[derive(Serialize)]
pub struct Tab {
    pub columns: Vec<Vec<Card>>,
    pub below: Vec<Card>,
}

impl Tab {
    fn of(columns: Vec<Vec<Card>>) -> Self {
        Self {
            columns,
            below: Vec::new(),
        }
    }

    pub fn cards(&mut self) -> impl Iterator<Item = &mut Vec<Card>> {
        self.columns
            .iter_mut()
            .chain(std::iter::once(&mut self.below))
    }
}

/// What the cards offer, and who may change what.
pub struct Offered<'a> {
    pub channels: &'a [Choice],
    pub places: &'a [Choice],
    pub roles: &'a [Choice],
    /// Only the owner of the server changes the anti-bot and the admin lock.
    pub is_owner: bool,
    /// The address of the simulator, to which `?rule=` is added.
    pub simulator: String,
    pub admin_requests: String,
    pub anti_raid: String,
}

/// Its duration, shown while `action` is a timeout.
fn timeout(config: &Config, name: &'static str, action: &'static str) -> Row {
    let mut row = fields(
        1,
        vec![number(
            config,
            name,
            "am_timeout_duration_sec",
            5,
            2_419_200,
            "",
        )],
    );
    if let Row::Fields { when: shown, .. } = &mut row {
        *shown = shown_when(action, "TIMEOUT");
    }
    row
}

fn single_field_row(field: Field) -> Row {
    fields(1, vec![field])
}
