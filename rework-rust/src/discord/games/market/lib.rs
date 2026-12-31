//! `/market`, where the players sell to each other (`marketplacePanel.ts`): one message, whose
//! buttons lead to the stall, a listing, one's own listings and the sale of a piece. What
//! they do is in `guild_adventures::auction_house`.
mod asked;
mod listing;
mod pressed;
mod sale;
mod stall;
mod texts;

use runique::prelude::AEngine;

use discord_game_screens::Panel;
use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Module, Requested, SentForm, Task},
    server::servers::{is_served_here, runs},
};
use guild_adventures::auction_house::end_those_due;

const KEY: &str = "marketplace";

pub static MODULE: Module = Module {
    commands: &[Command::typed("market", |call| {
        Box::pin(pressed::opened(call))
    })],
    components: &[
        Component::button(CustomId::StartsWith("mkt:"), |call| {
            Box::pin(pressed::pressed(call))
        }),
        Component::menu(CustomId::StartsWith("mkt:"), |call| {
            Box::pin(pressed::pressed(call))
        }),
    ],
    forms: &[SentForm::new(CustomId::StartsWith("mkt:"), |call| {
        Box::pin(pressed::sent(call))
    })],
    tasks: &[Task {
        name: "marketplace-expiration",
        times: "*/10 * * * *",
        run: |engine| Box::pin(end_listings(engine)),
    }],
    requests: &[
        Requested {
            name: "market_buy",
            run: |request| Box::pin(asked::buy_from_site(request)),
        },
        Requested {
            name: "market_items_deleted",
            run: |request| Box::pin(asked::close_deleted(request)),
        },
        Requested {
            name: "market_reset",
            run: |request| Box::pin(asked::close_all(request)),
        },
    ],
    ..Module::of(Some(KEY))
};

/// The buttons of the market.
struct Market;

impl Panel for Market {
    const PREFIX: &'static str = "mkt";
    const HOME: (&'static str, &'static [&'static str]) = ("view", &["shop", "all", "0"]);
    const HOME_LABEL: &'static str = "mkt_btn_back";
}

async fn end_listings(engine: &AEngine) -> Result<(), Failed> {
    let is_open = |data_id: String| async move { runs(engine, &data_id, KEY).await };
    Ok(end_those_due(&engine.db, is_served_here, is_open).await?)
}
