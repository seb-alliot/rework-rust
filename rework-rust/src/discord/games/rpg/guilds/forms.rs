//! What a player types about their guild.
use crate::hub::AMOUNT;
use discord_game_screens::{Panel, Rpg, Seat};
use discord_shared::screens::forms::{Form, TextField};
use entities_games::rpg_guild::Model as Guild;
use guild_adventures::guilds::founding::PRICE;

/// What `rpg:` calls the forms once sent.
pub const FOUNDING: &str = "guildcreatesubmit";
pub const JOINING: &str = "guildjoinsubmit";
pub const DEPOSIT: &str = "guilddepositsubmit";
pub const EDITION: &str = "guildeditsubmit";

/// Their fields.
pub const NAME: &str = "nom";
pub const DESCRIPTION: &str = "description";
pub const EMBLEM: &str = "embleme";

const SHORTEST_NAME: u16 = 3;
const LONGEST_NAME: u16 = 32;

pub fn founding(seat: &Seat<'_>) -> Form {
    let price = PRICE.to_string();
    let title = seat.said_with("rpg_hub_guild_create_modal_title", &[("cost", &price)]);
    let description = TextField::paragraph(DESCRIPTION).at_most(256).optional();
    Form::new(Rpg::id(seat, FOUNDING, &[]), title)
        .with(
            seat.said("rpg_hub_guild_field_name"),
            TextField::line(NAME).at_most(LONGEST_NAME),
        )
        .with(seat.said("rpg_hub_guild_field_desc"), description)
}

pub fn joining(seat: &Seat<'_>) -> Form {
    let title = seat.said("rpg_hub_guild_join_modal_title");
    Form::new(Rpg::id(seat, JOINING, &[]), title)
        .with(seat.said("rpg_hub_guild_field_name"), TextField::line(NAME))
}

pub fn deposit(seat: &Seat<'_>) -> Form {
    let title = seat.said("rpg_hub_guild_deposit_modal_title");
    Form::new(Rpg::id(seat, DEPOSIT, &[]), title).with(
        seat.said("rpg_hub_guild_field_amount"),
        TextField::line(AMOUNT),
    )
}

/// Filled in already: changing the emblem alone asks for nothing else.
pub fn edition(seat: &Seat<'_>, guild: &Guild) -> Form {
    let name = TextField::line(NAME)
        .at_least(SHORTEST_NAME)
        .at_most(LONGEST_NAME)
        .holding(&guild.name);
    let emblem = TextField::line(EMBLEM)
        .at_most(16)
        .holding(&guild.emoji)
        .optional();
    let description = TextField::paragraph(DESCRIPTION)
        .at_most(300)
        .holding(guild.description.as_deref().unwrap_or_default())
        .optional();
    let title = seat.said("rpg_guild_edit_modal_title");
    Form::new(Rpg::id(seat, EDITION, &[]), title)
        .with(seat.said("rpg_guild_edit_field_name"), name)
        .with(seat.said("rpg_guild_edit_field_emoji"), emblem)
        .with(seat.said("rpg_guild_edit_field_description"), description)
}
