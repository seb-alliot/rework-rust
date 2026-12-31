//! What the first one to beat a creature got, told to them and to the server.
use runique::prelude::*;

use base_discord::requests::messages::{Embed, Message, post};
use discord_game_screens::Seat;
use entities_games::rpg_monster::Model as Monster;
use guild_adventures::fights::{
    creatures::Prey,
    first_victory::{FirstVictory, Prize},
};
use guild_progression::players::Playing;

const FIRST_ONE: u32 = 0xfee75c;
const BETWEEN: &str = "  ·  ";

pub trait PrizeText {
    /// The prize in one line, empty when there is nothing in it.
    fn written(&self, seat: &Seat<'_>) -> String;
}

impl PrizeText for Prize {
    fn written(&self, seat: &Seat<'_>) -> String {
        let points = self.team.amount;
        let team = if self.team.is_to_guild {
            "rpg_first_kill_guild_xp"
        } else {
            "rpg_first_kill_clan_points"
        };
        let currency = &seat.settings().currency_emoji;
        let item = self.item.as_ref();
        let role = self.role_id.as_ref();
        let title = self.title_name.as_ref();
        let parts = [
            (self.coins > 0).then(|| format!("{currency} +{}", self.coins)),
            (self.xp > 0).then(|| format!("+{} XP", self.xp)),
            item.map(|(emoji, name)| format!("{emoji} {name}")),
            (points > 0).then(|| seat.said_with(team, &[("points", &points.to_string())])),
            // A role named in an embed notifies nobody.
            role.map(|id| seat.said_with("rpg_first_kill_role", &[("role", &format!("<@&{id}>"))])),
            title.map(|title| seat.said_with("rpg_first_kill_title", &[("title", title)])),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        parts.join(BETWEEN)
    }
}

pub trait Announced: FirstVictory {
    /// The keys of the title and of the text, and what the text calls who was beaten.
    const TEXTS: (&'static str, &'static str, &'static str);

    fn shown_name(&self) -> String;

    /// Told to the servers that only announce the bosses too.
    fn is_rare(&self) -> bool;

    /// Tells the server who was first, where the staff asked for it. A prize with nothing in
    /// it is kept quiet. A failure is only logged.
    fn announce(&self, seat: &Seat<'_>, prize: &Prize) -> impl Future<Output = ()> + Send {
        async move {
            let settings = seat.settings();
            let is_told = match settings.first_kill_announce.as_str() {
                "ALL" => true,
                "BOSSES" => self.is_rare(),
                _ => false,
            };
            let prize = prize.written(seat);
            let channel_id = settings.first_kill_channel_id.as_deref();
            let channel_id = channel_id.filter(|id| !id.is_empty());
            let Some(channel_id) = channel_id.filter(|_| is_told && !prize.is_empty()) else {
                return;
            };
            let (title, text, beaten) = Self::TEXTS;
            let user = format!("<@{}>", seat.user_id());
            let name = self.shown_name();
            let values = [("user", user.as_str()), (beaten, name.as_str())];
            let embed = Embed {
                title: seat.said(title),
                description: Some(seat.said_with(text, &values)),
                color: FIRST_ONE,
                fields: vec![(seat.said("rpg_first_kill_field_reward"), prize, false)],
                ..Embed::default()
            };
            if let Err(error) = post(channel_id, &Message::embed(embed)).await {
                let guild_id = seat.guild_id();
                tracing::warn!(%error, guild_id, channel_id, "premier vainqueur non annoncé");
            }
        }
    }
}

impl Announced for Monster {
    const TEXTS: (&'static str, &'static str, &'static str) = (
        "rpg_first_kill_announce_title",
        "rpg_first_kill_announce_desc",
        "monster",
    );

    fn shown_name(&self) -> String {
        self.signed()
    }

    fn is_rare(&self) -> bool {
        self.is_boss
    }
}
