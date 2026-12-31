//! The coins members give each other: the rules are those of the game
//! (`guild_progression::purses`), told in the words of the bot.
use runique::prelude::*;

use discord_shared::{
    language::{said, said_with},
    server::servers,
};
use entities_games::economy_config::{Entity, Model as Settings};
use guild_core::network::data_server_of;
use guild_progression::{players::Member, purses::Purse, refusals::Stopped};

const ECONOMY: &str = "economy";
const USUAL_CURRENCY: &str = "🪙";

/// How the coins of a server go round.
pub struct Economy {
    /// Both the module and its own switch.
    pub is_on: bool,
    pub currency: String,
    /// `None` for a server that set nothing up: its economy isn't open.
    settings: Option<Settings>,
}

/// Who gives, to whom, and how many coins.
pub struct Transfer<'a> {
    pub giver_id: &'a str,
    pub receiver_id: &'a str,
    pub amount: i32,
}

impl Economy {
    pub async fn of(engine: &AEngine, guild_id: &str) -> Result<Self, DbErr> {
        let db = &engine.db;
        let data_id = data_server_of(db, guild_id, Entity).await;
        let (is_running, settings) = tokio::try_join!(
            servers::runs(engine, guild_id, ECONOMY),
            search!(Entity => GuildId eq data_id.as_str()).first(db),
        )?;
        let saved = settings.as_ref();
        Ok(Self {
            is_on: is_running && saved.is_some_and(|saved| saved.enabled),
            currency: saved
                .map_or(USUAL_CURRENCY, |saved| saved.currency_emoji.as_str())
                .to_string(),
            settings,
        })
    }

    /// Moves the coins, all or none of them; gives why it is refused, `None` once done.
    pub async fn transfer(
        &self,
        engine: &AEngine,
        guild_id: &str,
        sent: &Transfer<'_>,
        lang: Lang,
    ) -> Result<Option<String>, DbErr> {
        let Some(settings) = &self.settings else {
            return Ok(Some(said(lang, "eco_err_module_disabled")));
        };
        let giver = Member {
            engine,
            guild_id,
            user_id: sent.giver_id,
            settings,
        };
        match giver.transfer(sent.receiver_id, sent.amount).await {
            Ok(_) => Ok(None),
            Err(Stopped::Refused(why)) => Ok(Some(said_with(lang, why.text, &why.values()))),
            Err(Stopped::Database(error)) => Err(error),
        }
    }
}
