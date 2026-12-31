//! What the last action did, told at the top of the next screen.
use discord_game_screens::Seat;
use guild_rpg::tower::{
    choices::{EventId, FoeRank},
    engine::notices::{
        CaptiveGift, Climbed, EventEnd, GiftKind, LockKind, LockProgress, Notice, Victory,
    },
    numbers::blessings::blessing,
};

use super::names::TowerNames;

pub trait NoticeTexts: TowerNames {
    /// `None` when there is nothing to tell.
    fn notice(&self, notice: &Notice) -> Option<String> {
        let coin = self.coin();
        let line = |icon: &str, told: String| format!("{} {told}", self.icon(icon));
        // A text about gold, which most of them are.
        let paid = |icon: &str, text: &str, gold: &f64| {
            line(icon, self.told(text, &[("gold", gold), ("coin", &coin)]))
        };
        let healed = |icon: &str, text: &str, hp: &f64| line(icon, self.told(text, &[("hp", hp)]));
        let plain = |icon: &str, text: &str| line(icon, self.told(text, &[]));
        Some(match notice {
            Notice::Victory(victory) => self.victory(victory),
            Notice::Treasure { gold, lock } => {
                let found = if *gold > 0.0 {
                    paid("rpgChest", "tower_notice_treasure", gold)
                } else {
                    plain("rpgChest", "tower_notice_chest_item")
                };
                format!("{found}{}", self.lock_line(*lock))
            }
            Notice::Wave { wave, waves, gold } => {
                let values: [(&str, &dyn std::fmt::Display); 4] = [
                    ("wave", wave),
                    ("waves", waves),
                    ("gold", gold),
                    ("coin", &coin),
                ];
                line("rpgWar", self.told("tower_notice_wave", &values))
            }
            Notice::Exit {
                exit,
                climbed,
                is_conquered,
            } => {
                let text = if *is_conquered {
                    "tower_notice_exit_conquered"
                } else {
                    "tower_notice_exit"
                };
                let exit = self.told(text, &[("exit", &self.room(*exit))]);
                let climbed = self.climbed_line(climbed.as_ref(), "");
                format!("{}{climbed}", line("rpgUp", exit))
            }
            Notice::Trap {
                is_dodged: true, ..
            } => plain("warning", "tower_notice_trap_dodged"),
            Notice::Trap { damage, .. } => healed("warning", "tower_notice_trap", damage),
            Notice::Hired { gold } => paid("rpgClan", "tower_notice_hired", gold),
            Notice::Learned { name, emoji, gold } => {
                let values: [(&str, &dyn std::fmt::Display); 4] = [
                    ("emoji", emoji),
                    ("name", name),
                    ("gold", gold),
                    ("coin", &coin),
                ];
                line("rpgXp", self.told("tower_notice_learned", &values))
            }
            Notice::Ambush { damage } => healed("warning", "tower_notice_ambush", damage),
            Notice::Wanderer { before } => {
                // What the room gave stays told, before the attack that followed.
                let before = before.as_deref().and_then(|before| self.notice(before));
                let before = before.map(|before| format!("{before}\n"));
                let attack = plain("warning", "tower_notice_wanderer");
                format!("{}{attack}", before.unwrap_or_default())
            }
            Notice::Oracle { gold, is_revealed } => {
                let text = if *is_revealed {
                    "tower_notice_oracle_revealed"
                } else {
                    "tower_notice_oracle_path"
                };
                paid("star", text, gold)
            }
            Notice::Collapsed => plain("warning", "tower_notice_collapsed"),
            Notice::TollPaid { gold, climbed } => {
                let climbed = self.climbed_line(climbed.as_ref(), "");
                format!("{}{climbed}", paid("coins", "tower_notice_toll_paid", gold))
            }
            Notice::FountainDrink { hp, cost } => {
                let values: [(&str, &dyn std::fmt::Display); 3] =
                    [("hp", hp), ("gold", cost), ("coin", &coin)];
                let told = self.told("tower_notice_fountain_drink", &values);
                line("rpgPotion", told)
            }
            Notice::FountainDonate { gold } => paid("coins", "tower_notice_fountain_donate", gold),
            Notice::MentorEmpty => plain("rpgXp", "tower_notice_mentor_empty"),
            Notice::Campfire { hp } => healed("rpgRest", "tower_notice_campfire", hp),
            Notice::Potion { hp } => healed("rpgPotion", "tower_log_potion", hp),
            Notice::Equipped { name, .. } => {
                let told = self.told("tower_notice_equipped", &[("name", name)]);
                line("success", told)
            }
            Notice::Scrapped { gold } => paid("rpgSell", "tower_notice_scrapped", gold),
            Notice::Blessed { id, rank } => {
                let icon = self.icon(blessing(id)?.icon);
                let values: [(&str, &dyn std::fmt::Display); 3] = [
                    ("emoji", &icon),
                    ("name", &self.blessing(id)),
                    ("rank", rank),
                ];
                line("rpgEnchant", self.told("tower_notice_blessed", &values))
            }
            Notice::Bought { .. } => plain("rpgShop", "tower_notice_bought"),
            Notice::Fled { gold } => paid("rpgLeave", "tower_notice_fled", gold),
            Notice::Rerolled => plain("rpgRefresh", "tower_notice_rerolled"),
            Notice::Event(end) => line("rpgMap", self.event_end(end)),
        })
    }

    fn victory(&self, victory: &Victory) -> String {
        let foe = self.foe_icon(&victory.emoji, FoeRank::Combat);
        let coin = self.coin();
        let text = if victory.healed > 0.0 {
            "tower_notice_victory_healed"
        } else {
            "tower_notice_victory"
        };
        let mut told = self.told(
            text,
            &[
                ("emoji", &foe),
                ("name", &victory.name),
                ("gold", &victory.gold),
                ("coin", &coin),
                ("hp", &victory.healed),
            ],
        );
        // Their gear is on the screen of the loot, right after.
        if let Some(user_id) = &victory.ghost {
            let user = format!("<@{user_id}>");
            let ghost = self.told("tower_notice_ghost", &[("user", &user)]);
            told.push_str(&format!("\n> {} {ghost}", self.icon("rpgChest")));
        }
        if let Some(gift) = victory.captive {
            let gift = self.captive_line(gift);
            told.push_str(&format!("\n> {} {gift}", self.icon("rpgKey")));
        }
        let end = match &victory.climbed {
            Some(climbed) => self.climbed_line(Some(climbed), "rpgUp"),
            None => self.lock_line(victory.lock),
        };
        told.push_str(&end);
        told
    }

    /// What the freed prisoner gave.
    fn captive_line(&self, gift: CaptiveGift) -> String {
        match gift.kind {
            GiftKind::Ally => self.told("tower_captive_ally", &[]),
            GiftKind::Potion => self.told("tower_captive_potion", &[]),
            GiftKind::Gold => {
                let values: [(&str, &dyn std::fmt::Display); 2] =
                    [("gold", &gift.amount), ("coin", &self.coin())];
                self.told("tower_captive_gold", &values)
            }
        }
    }

    /// The floor reached, on a line of its own; `icon` may be empty.
    fn climbed_line(&self, climbed: Option<&Climbed>, icon: &str) -> String {
        let Some(climbed) = climbed else {
            return String::new();
        };
        let floor = self.floor_title(climbed.floor, &climbed.name);
        let told = self.told("tower_notice_climbed", &[("floor", &floor)]);
        if icon.is_empty() {
            format!("\n> {told}")
        } else {
            format!("\n> {} {told}", self.icon(icon))
        }
    }

    /// The key found or the seal lit, on a line of its own.
    fn lock_line(&self, lock: Option<LockProgress>) -> String {
        let Some(lock) = lock else {
            return String::new();
        };
        let (icon, text) = match lock.kind {
            LockKind::Key => ("rpgKey", "tower_notice_key"),
            LockKind::Seal => ("rpgShard", "tower_notice_seal"),
        };
        let told = self.told(text, &[("done", &lock.done), ("needed", &lock.needed)]);
        format!("\n> {} {told}", self.icon(icon))
    }

    fn event_end(&self, end: &EventEnd) -> String {
        if end.option == 1 && end.id != EventId::Spring {
            return self.told("tower_event_result_leave", &[]);
        }
        let text = match (end.id, end.option) {
            (EventId::BloodAltar, _) => "tower_event_result_blood_altar",
            (EventId::Gambler, _) if end.won == Some(true) => "tower_event_result_gambler_won",
            (EventId::Gambler, _) => "tower_event_result_gambler_lost",
            (EventId::Spring, 0) => "tower_event_result_spring_heal",
            (EventId::Spring, _) => "tower_event_result_spring_potion",
            (EventId::Blacksmith, _) => "tower_event_result_blacksmith",
            (EventId::CursedPact, _) => "tower_event_result_cursed_pact",
        };
        let (name, coin) = (end.item.as_deref().unwrap_or_default(), self.coin());
        self.told(
            text,
            &[
                ("hp", &end.amount),
                ("gold", &end.amount),
                ("name", &name),
                ("coin", &coin),
            ],
        )
    }
}

impl NoticeTexts for Seat<'_> {}
