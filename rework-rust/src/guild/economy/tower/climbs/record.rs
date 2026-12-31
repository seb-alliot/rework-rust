//! A new record of the season, told in the channel the server chose.
use runique::prelude::*;

use super::PlayedTower;
use crate::in_words_of_bot;
use base_discord::requests::{
    attached_files::AttachedFile,
    messages::{self, Embed, Message},
};
use guild_core::language::spoken_on;

const COLOR: u32 = 0x8b_5c_f6;
/// The name its picture goes by.
pub const PICTURE_NAME: &str = "tour.png";

/// Somebody climbed higher than anyone this season. Whoever receives it announces it: the
/// picture that goes with it is drawn above this crate.
#[derive(Clone, Debug)]
pub struct NewRecord {
    pub guild_id: String,
    pub user_id: String,
    pub floors: i32,
    /// The name of the tower, and how often a guardian holds its floors.
    pub name: String,
    pub boss_every: i32,
    pub channel_id: String,
}

impl NewRecord {
    /// `None` when the server wants none announced.
    pub(super) fn of(
        tower: &PlayedTower,
        guild_id: &str,
        user_id: &str,
        floors: i32,
    ) -> Option<Self> {
        let rules = tower.rules();
        Some(Self {
            channel_id: rules.announce_channel_id?.to_string(),
            guild_id: guild_id.to_string(),
            user_id: user_id.to_string(),
            floors,
            name: rules.name.to_string(),
            boss_every: rules.boss_every,
        })
    }

    /// Posts it, with `picture` when it could be drawn. The climb is settled already: a
    /// failure is only logged.
    pub async fn announce(&self, db: &ADb, picture: Option<Vec<u8>>) {
        let lang = spoken_on(db, &self.guild_id).await;
        let (user, floors) = (format!("<@{}>", self.user_id), self.floors.to_string());
        let about = [("user", user.as_str()), ("floors", floors.as_str())];
        let title = [("name", self.name.as_str())];
        let embed = Embed {
            title: in_words_of_bot(&lang, "tower_announce_title", &title),
            description: Some(in_words_of_bot(&lang, "tower_announce_desc", &about)),
            color: COLOR,
            image: picture
                .is_some()
                .then(|| format!("attachment://{PICTURE_NAME}")),
            ..Embed::default()
        };
        let files = picture.into_iter().map(|content| AttachedFile {
            name: PICTURE_NAME.to_string(),
            content: content.into(),
        });
        let message = Message {
            files: files.collect(),
            ..Message::embed(embed)
        };
        if let Err(error) = messages::post(&self.channel_id, &message).await {
            let guild_id = &self.guild_id;
            tracing::warn!(%error, guild_id, "annonce du record de la Tour non envoyée");
        }
    }
}
