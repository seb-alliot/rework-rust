//! The card of a character, ready to be drawn (`renderCharacterCard` as called by
//! `buildHubContainer`).
use twilight_model::user::User;

use super::gear::Gear;
use base_discord::requests::attached_files::AttachedFile;
use base_discord_people::identities::{IMAGES, usual_avatar};
use discord_game_screens::{Seat, icons::gauge_number};
use discord_shared::calls::shown_name;
use entities_games::{
    rpg_guild::Model as Guild, rpg_profile::Model as Player, rpg_title::Model as Title,
};
use guild_progression::{
    characters::xp_to_leave,
    players::{Playing, slots::Wears},
};
use guild_rpg::{characters::statistics::Statistics, fighters::classes::class};
use guild_rpg_pictures::character_card::{CardGauge, CardTitle, CharacterCard, PICTURE_NAME};

/// All the card is made of.
pub(super) struct Drawn<'a> {
    pub(super) seat: &'a Seat<'a>,
    pub(super) account: &'a User,
    pub(super) player: &'a Player,
    pub(super) statistics: &'a Statistics,
    pub(super) gear: &'a Gear,
    pub(super) guild: Option<&'a Guild>,
    pub(super) title: Option<&'a Title>,
}

impl Drawn<'_> {
    /// `None` when it can't be drawn: the sheet is then written in words.
    pub(super) async fn card(&self) -> Option<AttachedFile> {
        let (seat, player) = (self.seat, self.player);
        // A whole number, like all those of the statistics.
        let most_health = self.statistics.max_health as i64;
        let health = i64::from(player.health).min(most_health);
        let most_energy = player.most_energy(seat.settings());
        let title = self.title.map(|title| CardTitle {
            name: title.name.clone(),
            color: title.color.clone(),
        });
        let guild = self.guild;
        let card = CharacterCard {
            name: shown_name(None, self.account).to_string(),
            avatar_url: Some(picture_of(self.account)),
            level: player.level,
            class_name: class(player.class_name.as_deref()).map(|class| class.name.to_string()),
            statistics: *self.statistics,
            health: gauge(health, most_health),
            experience: gauge(player.xp.into(), xp_to_leave(player.level).into()),
            energy: gauge(player.energy.into(), most_energy.into()),
            slots: self.gear.on_card(seat, player),
            guild_name: guild.map(|guild| format!("{} {}", guild.emoji, guild.name)),
            title,
        };
        let content = card.draw(seat.call.lang).await?;
        Some(AttachedFile {
            name: PICTURE_NAME.to_string(),
            content,
        })
    }
}

fn gauge(current: i64, most: i64) -> CardGauge {
    CardGauge {
        current,
        most,
        shown: format!("{} / {}", gauge_number(current), gauge_number(most)),
    }
}

/// The avatar of the account, whatever the server shows.
fn picture_of(user: &User) -> String {
    let user_id = user.id.to_string();
    match user.avatar {
        Some(hash) => format!("{IMAGES}/avatars/{user_id}/{hash}.png?size=256"),
        None => usual_avatar(&user_id),
    }
}
