//! What a player wears, at the top of their bag: one text for the five slots, a section
//! each being more than a message holds.
use super::{
    item_texts::{ItemTexts, enchantment_names, named},
    title_menu::TitleMenu,
};
use base_discord::requests::messages::menus::Choice;
use discord_game_screens::{GameIcons, GameText, Seat};
use entities_games::{
    rpg_item::Model as Item, rpg_item_instance::Model as ForgedCopy, rpg_profile::Model as Player,
    rpg_title::Model as Title,
};
use guild_progression::players::{
    copies::Progression,
    slots::{SLOTS, Slot, Wears},
};

const LONGEST: usize = 3500;
const LONGEST_CHOICE: usize = 100;

/// The slots, and the choices of the menu that takes a piece off.
pub(super) struct Equipment {
    pub(super) written: String,
    pub(super) worn: Vec<Choice>,
}

/// The level that opens a slot, `None` for a player who reached it.
pub fn locked_until(slot: Slot, level: i32) -> Option<i32> {
    let opens = |level: &i32| Slot::open_at(*level).any(|open| open == slot);
    let opens_at = (1..).find(opens).unwrap_or(1);
    (level < opens_at).then_some(opens_at)
}

pub trait SlotTexts {
    fn slot_label(&self, slot: Slot) -> String;

    /// Which level opens the slot; `None` for a player who reached it.
    fn lock_on(&self, slot: Slot, level: i32) -> Option<String>;
}

impl SlotTexts for Seat<'_> {
    fn slot_label(&self, slot: Slot) -> String {
        let accessory = |number| self.said_number("rpg_profile_accessory_slot", "index", number);
        match slot {
            Slot::Weapon => self.said("rpg_card_slot_weapon"),
            Slot::Armor => self.said("rpg_card_slot_armor"),
            Slot::Accessory => accessory(1),
            Slot::Accessory2 => accessory(2),
            Slot::Accessory3 => accessory(3),
        }
    }

    fn lock_on(&self, slot: Slot, level: i32) -> Option<String> {
        let opens_at = locked_until(slot, level)?;
        Some(self.said_number("rpg_profile_slot_locked", "level", opens_at))
    }
}

pub(super) fn equipment(
    seat: &Seat<'_>,
    player: &Player,
    bag: &[(Item, i32)],
    copies: &[ForgedCopy],
) -> Equipment {
    let mut lines = Vec::with_capacity(SLOTS.len());
    let mut worn = Vec::new();
    for slot in SLOTS {
        let label = seat.slot_label(slot);
        if let Some(locked) = seat.lock_on(slot, player.level) {
            lines.push(format!("🔒 **{label}** — *{locked}*"));
            continue;
        }
        let item_id = player.worn_in(slot);
        let item = bag
            .iter()
            .map(|(item, _)| item)
            .find(|item| Some(item.id.as_str()) == item_id);
        let Some(item) = item else {
            let icon = seat.emojis.icon("rpgAccessory");
            let empty = seat.said("rpg_profile_slot_empty");
            lines.push(format!("{icon} **{label}** — *{empty}*"));
            continue;
        };
        let copy = copies
            .iter()
            .find(|copy| copy.equipped && copy.item_id == item.id);
        let copy = copy.map(Progression::of).unwrap_or_default();
        let icon = seat.emojis.item_kind(&item.kind);
        let name = named(item, copy.upgrade, |level| format!(" **+{level}**"));
        let mut about = vec![
            format!("{icon} **{label}** — {name}"),
            enchantment_names(&copy.enchantments, " · "),
            seat.numbers_of(item),
        ];
        about.retain(|line| !line.is_empty());
        lines.push(about.join("\n"));
        worn.push(Choice {
            label: item.name.shortened(LONGEST_CHOICE),
            value: item.id.clone(),
            description: label.as_description(),
            emoji: item.emoji.as_emoji(),
            is_chosen: false,
        });
    }
    Equipment {
        written: lines.join("\n"),
        worn,
    }
}

/// The title is worn like a piece, and says what it adds.
pub(super) fn title_line(seat: &Seat<'_>, title: Option<&Title>) -> String {
    let label = seat.said("rpg_inventory_title_slot");
    let Some(title) = title else {
        let none = seat.said("rpg_character_title_none");
        return format!("🎖️ **{label}** — *{none}*");
    };
    let bonuses = seat.bonuses_of(title);
    let line = format!("🎖️ **{label}** — {}", title.name);
    if bonuses.is_empty() {
        line
    } else {
        format!("{line}\n{bonuses}")
    }
}

/// The whole block, cut to what the message leaves it.
pub(super) fn block(seat: &Seat<'_>, title_line: Option<String>, equipment: &str) -> String {
    let head = seat.said("rpg_inventory_field_equipped");
    let written = match title_line {
        Some(title) => format!("{title}\n{equipment}"),
        None => equipment.to_string(),
    };
    format!("### {head}\n{}", written.shortened(LONGEST))
}
