//! Playing the game of a server: what a player does with their character, whichever screen
//! asks for it. The rules without a database are in `guild_rpg`, what is written on a player
//! by any module in `guild_progression`, what the dashboard sets in `guild_economy`.
pub mod arena;
pub mod auction_house;
pub mod bag_uses;
pub mod bestiary;
pub mod black_market;
pub mod catalog;
pub mod character;
pub mod dungeons;
pub mod fights;
pub mod fishing;
pub mod goals;
pub mod guilds;
pub mod journeys;
pub mod shops;
pub mod staff;
pub mod workshop;
