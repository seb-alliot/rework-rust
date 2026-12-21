//! The shop that opens when no one expects it.
use runique::prelude::*;

use super::answer::Config;
use crate::pages::dashboard::shared::form_choices::{Choice, SelectOption, keeping};

const ANNOUNCES: [(&str, &str); 3] = [
    ("NONE", "eco_bm_announce_none"),
    ("CHANNEL", "eco_bm_announce_channel"),
    ("CHANNEL_ROLE", "eco_bm_announce_channel_role"),
];

#[derive(Serialize)]
pub struct BlackMarket {
    announces: Vec<SelectOption>,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
}

impl BlackMarket {
    pub fn of(config: &Config, channels: Vec<Choice>, roles: Vec<Choice>) -> Self {
        Self {
            announces: ANNOUNCES
                .into_iter()
                .map(|(value, name)| {
                    SelectOption::of(value, name, value == config.black_market_announce)
                })
                .collect(),
            channels: keeping(channels, &[&config.black_market_channel_id], "#"),
            roles: keeping(roles, &[&config.black_market_role_id], "@"),
        }
    }
}
