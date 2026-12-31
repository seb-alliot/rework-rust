//! The sheet of a creature: what it is worth, what it leaves, and the fights of the player
//! against it.
use super::{
    BestiaryScreen, BestiaryTexts,
    tracking::{FROM_SHEET, Tracks},
};
use crate::fights::{CountedDown, prize::PrizeText};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors, lists::LONGEST_FIELD,
};
use discord_shared::screens::embeds;
use entities_games::rpg_monster::Model as Monster;
use guild_adventures::{
    bestiary::{Entry, HuntBook, Record, first_victor, titles_of},
    fights::{
        creatures::Prey,
        first_victory::{FirstVictory, Prize},
        outcome::USUAL_ITEM,
    },
};
use guild_economy::formulaires::drops_in;
use guild_progression::{players::Playing, quests::teams::Brought, refusals::Stopped};
use guild_rpg::chance::js_numbers::rounded;

const LONGEST_TITLE: usize = 256;

type Field = (String, String, bool);

pub(super) struct CreatureSheet<'a> {
    pub(super) creature_id: &'a str,
    pub(super) back: BestiaryScreen,
}

impl Screen for CreatureSheet<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let book = HuntBook::read(seat).await?;
        let mut entries = book.entries.into_iter();
        let entry = entries.find(|entry| entry.creature.id == self.creature_id);
        let entry = entry.filter(|entry| entry.record.is_discovered());
        let Some(Entry { creature, record }) = entry else {
            let title = seat.said("rpg_bestiary_empty_title");
            let why = seat.said("rpg_bestiary_entry_unknown");
            let embed = embeds::failure(seat.call.lang, &title, why).await;
            return Ok(Rpg::alone(seat, embed));
        };

        let mut fields = figures(seat, &creature);
        fields.extend(fought(seat, &record));
        let titles = titles_of(seat.db(), &creature).await?;
        let title_name = |id: &Option<String>| id.as_ref().and_then(|id| titles.get(id)).cloned();
        if let Some(first) = first_victor(seat, &creature).await? {
            let (user, day) = (
                format!("<@{}>", first.user_id),
                format!("<t:{}:d>", first.created_at.and_utc().timestamp()),
            );
            let values = [("user", user.as_str()), ("date", day.as_str())];
            let told = seat.said_with("rpg_bestiary_first_kill_value", &values);
            fields.push((seat.said("rpg_bestiary_field_first_kill"), told, false));
        } else {
            // The prize still waits for somebody.
            let bounty = bounty(seat, &creature, title_name(&creature.first_kill_title_id));
            let bounty = bounty.written(seat);
            if !bounty.is_empty() {
                let name = seat.said("rpg_bestiary_field_first_kill_bounty");
                fields.push((name, bounty, false));
            }
        }
        if let Some(title) = title_name(&creature.win_title_id) {
            let name = seat.said("rpg_bestiary_field_win_title");
            fields.push((name, format!("**{title}**"), false));
        }
        if let Some(last) = record.last_fought_at {
            let name = seat.said("rpg_bestiary_field_last");
            fields.push((name, last.counted_down(), true));
        }

        let embed = Embed {
            title: format!("{}{}", creature.signed(), seat.boss_tag(&creature))
                .shortened(LONGEST_TITLE),
            description: Some(format!("*{}*", creature.description)),
            color: if creature.is_boss {
                colors::COMBAT
            } else {
                colors::WILD
            },
            fields,
            ..Embed::default()
        };
        let hunter = seat.player().await?;
        let mut buttons = Vec::with_capacity(3);
        if creature.may_be_tracked_at(hunter.level) {
            let is_tracked = hunter.tracked_monster_id.as_ref() == Some(&creature.id);
            buttons.push(seat.track_button(&creature.id, is_tracked, FROM_SHEET, self.back));
        }
        let back = self.back.id(seat, self.back.page);
        let back = Button::new(Style::Secondary, back, seat.said("rpg_bestiary_back_btn"));
        buttons.push(back.with_emoji(&seat.emojis.icon("rpgBestiary")));
        buttons.push(Rpg::home_button(seat));
        Ok(View::of_embeds(vec![embed]).with_rows([Component::buttons(buttons)]))
    }
}

/// What the creature is worth, what beating it brings, and what it may leave.
fn figures(seat: &Seat<'_>, creature: &Monster) -> Vec<Field> {
    let icon = |name: &str| seat.emojis.icon(name);
    let level = creature.level.to_string();
    let sheet = format!(
        "{} {}\n{} **{}**  {} **{}**\n{} **{}**  {} **{}**",
        icon("star"),
        seat.said_with("rpg_bestiary_level", &[("level", &level)]),
        icon("rpgHp"),
        creature.health,
        icon("rpgAtk"),
        creature.attack,
        icon("rpgDef"),
        creature.defense,
        icon("rpgSpd"),
        creature.speed,
    );
    let mut rewards = format!(
        "{} **{}** XP\n{} **{}**",
        icon("rpgXp"),
        creature.xp_reward,
        icon("coins"),
        creature.coin_reward,
    );
    if creature.clan_points > 0 {
        rewards.push_str(&format!(
            "\n{} **{}**",
            icon("rpgClan"),
            creature.clan_points
        ));
    }
    let drops = drops_in(&creature.drops);
    let drops: Vec<String> = drops
        .iter()
        .map(|drop| {
            let percent = rounded(drop.chance * 100.0);
            format!("{} **{}** — {percent} %", drop.emoji, drop.item_name)
        })
        .collect();
    let drops = if drops.is_empty() {
        seat.said("rpg_bestiary_no_drop")
    } else {
        drops.join("\n").shortened(LONGEST_FIELD)
    };
    vec![
        (seat.said("rpg_bestiary_field_sheet"), sheet, true),
        (seat.said("rpg_bestiary_field_rewards"), rewards, true),
        (seat.said("rpg_bestiary_field_drops"), drops, false),
    ]
}

/// The fights of the player, and what they brought.
fn fought(seat: &Seat<'_>, record: &Record) -> [Field; 2] {
    let fights = seat.said_with(
        "rpg_bestiary_record_value",
        &[
            ("kills", &record.kills.to_string()),
            ("defeats", &record.defeats.to_string()),
            ("best", &record.best.to_string()),
            ("dealt", &record.dealt.to_string()),
            ("taken", &record.taken.to_string()),
        ],
    );
    let spoils = seat.said_with(
        "rpg_bestiary_spoils_value",
        &[
            ("coins", &record.coins.to_string()),
            ("xp", &record.xp.to_string()),
        ],
    );
    [
        (seat.said("rpg_bestiary_field_record"), fights, false),
        (seat.said("rpg_bestiary_field_spoils"), spoils, true),
    ]
}

/// What waits for the first one to beat the creature. Nobody did: the mode of the server
/// says who the points would go to.
fn bounty(seat: &Seat<'_>, creature: &Monster, title_name: Option<String>) -> Prize {
    let promised = creature.promised();
    Prize {
        coins: i64::from(promised.coins),
        xp: i64::from(promised.xp),
        item: promised
            .item_name
            .map(|name| (USUAL_ITEM.to_string(), name.to_string())),
        team: Brought {
            amount: i64::from(promised.team_points),
            is_to_guild: seat.settings().raid_team_mode == "RPG_GUILD",
        },
        role_id: promised.role_id.map(ToString::to_string),
        title_name,
    }
}
