//! Who plays, from what they typed or pressed, and the answers they get.
use runique::prelude::*;

use crate::view::View;
use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::Call,
};
use entities_games::economy_config::{Entity, Model as Settings};
use guild_core::network::data_server_of;
use guild_progression::{game_settings, players::Playing, refusals::Stopped};

pub struct Seat<'a> {
    pub call: &'a Call,
    pub emojis: Emojis,
    guild_id: &'a str,
    settings: Settings,
    /// Whether nothing is shown yet: a command, not a button of a screen.
    is_opening: bool,
}

impl Playing for Seat<'_> {
    fn engine(&self) -> &AEngine {
        &self.call.engine
    }

    fn guild_id(&self) -> &str {
        self.guild_id
    }

    fn user_id(&self) -> &str {
        &self.call.user_id
    }

    fn settings(&self) -> &Settings {
        &self.settings
    }
}

impl<'a> Seat<'a> {
    /// Who pressed a button, answered a menu or a form; `None` outside a server.
    pub async fn of(call: &'a Call) -> Result<Option<Self>, DbErr> {
        let Some(guild_id) = call.guild_id.as_deref() else {
            return Ok(None);
        };
        let db = &call.engine.db;
        let data_id = data_server_of(db, guild_id, Entity).await;
        Ok(Some(Self {
            call,
            emojis: Emojis::of_discord().await,
            guild_id,
            settings: game_settings::of_server(db, &data_id).await?,
            is_opening: false,
        }))
    }

    /// The same for who typed a command: their screen is a new message.
    pub async fn of_command(call: &'a Call) -> Result<Option<Self>, DbErr> {
        let seat = Self::of(call).await?;
        Ok(seat.map(|seat| Self {
            is_opening: true,
            ..seat
        }))
    }

    pub fn said(&self, text: &str) -> String {
        said(self.call.lang, text)
    }

    pub fn said_with(&self, text: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, text, values)
    }

    /// Shows a screen: over the one they used, or as an answer to their command.
    pub async fn show(&self, view: View) -> Result<(), Failed> {
        let message = view.into_message().await;
        if self.is_opening && !self.call.has_begun() {
            self.call.answer(&message).await
        } else {
            self.call.update(message).await
        }
    }

    /// Tells the player alone why the game refused, or that it failed.
    pub async fn refuse(&self, why: Stopped) -> Result<(), Failed> {
        let told = match why {
            Stopped::Refused(refusal) => self.said_with(refusal.text, &refusal.values()),
            Stopped::Database(error) => {
                tracing::error!(%error, guild_id = self.guild_id, "action du jeu impossible");
                self.said("rpg_generic_error_desc")
            }
        };
        self.tell_error(told).await
    }

    /// The end of an action: what broke is told as the game tells it.
    pub async fn conclude(&self, done: Result<(), Failed>) -> Result<(), Failed> {
        let Err(failure) = done else {
            return Ok(());
        };
        if failure.is_expired() {
            return Err(failure);
        }
        tracing::error!(error = %failure, guild_id = self.guild_id, "écran du jeu impossible");
        self.tell_error(self.said("rpg_generic_error_desc")).await
    }

    /// Tells the player alone something went wrong, in the words given.
    pub async fn tell_error(&self, told: String) -> Result<(), Failed> {
        self.tell_failure("rpg_generic_error_title", told).await
    }

    /// Tells the player alone why nothing was done, under the title `title`.
    pub async fn tell_failure(&self, title: &str, told: String) -> Result<(), Failed> {
        let embed = embeds::failure(self.call.lang, &self.said(title), told).await;
        self.call.answer_privately(&Message::embed(embed)).await
    }
}
