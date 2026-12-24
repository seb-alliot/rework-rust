//! The dungeons: bosses of the bestiary fought in a row, without a rest.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Known,
    figures::Figure,
    prizes::{Fact, Names, Offered, Prize, Prizes},
    titles,
};
use crate::formulaires::economy::role_playing::MOST_FLOORS;
use crate::guild::economy::dungeons;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    emojis::Emojis,
    form_choices::{self, Choice},
    translated_texts::{number, text, text_with, without_custom_emoji},
};

/// The bot's own limits.
const LEVEL: (i64, i64) = (1, 1000);
const ENERGY: (i64, i64) = (0, 1000);
const WAIT: (i64, i64) = (0, 720);

const CHEST: Names = Names {
    coins: "completionCoins",
    xp: "completionXp",
    item: "completionItemName",
    title: "completionTitleId",
    role: "completionRoleId",
};
const FIRST_CLEAR: Names = Names {
    coins: "firstClearCoins",
    xp: "firstClearXp",
    item: "firstClearItemName",
    title: "firstClearTitleId",
    role: "firstClearRoleId",
};

/// `/economy/dungeons`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    dungeons: Vec<Dungeon>,
    bosses: Vec<Boss>,
    limits: Limits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    floors_max: usize,
    dungeons_max: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dungeon {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    emoji: String,
    level_required: i64,
    energy_cost: i64,
    cooldown_hours: i64,
    boss_names: Vec<String>,
    completion_coins: i64,
    completion_xp: i64,
    completion_item_name: Option<String>,
    completion_title_id: Option<String>,
    completion_role_id: Option<String>,
    first_clear_coins: i64,
    first_clear_xp: i64,
    first_clear_item_name: Option<String>,
    first_clear_title_id: Option<String>,
    first_clear_role_id: Option<String>,
    enabled: bool,
    floors: Vec<Floor>,
    runs: i64,
    completions: i64,
    defeats: i64,
    completion_title: Option<Named>,
    first_clear_title: Option<Named>,
    /// Who went through it before anyone else.
    first_clear: Option<Winner>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Floor {
    boss_name: String,
    /// `false` once its boss is gone from the bestiary: no one enters anymore.
    found: bool,
    emoji: Option<String>,
    level: Option<i64>,
    boss_enabled: Option<bool>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Winner {
    user_id: String,
    display_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boss {
    name: String,
    emoji: String,
    level: i64,
    health: i64,
    xp_reward: i64,
    coin_reward: i64,
    /// Off in the bestiary, it is only met in the dungeons.
    enabled: bool,
}

#[derive(Serialize)]
pub struct DungeonsTab {
    dungeons: Vec<Card>,
    /// There is no dungeon without one.
    has_bosses: bool,
    may_add: bool,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Card {
    emoji: Vec<Piece>,
    name: String,
    description: String,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows.
    switches: String,
    is_broken: bool,
    floors: Vec<Row>,
    /// What it takes to enter.
    needs: [Fact; 3],
    chest: Vec<Fact>,
    first_clear: Vec<Fact>,
    winner: Option<Holder>,
    stats: String,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Row {
    emoji: Vec<Piece>,
    name: String,
    level: String,
    is_exclusive: bool,
    is_missing: bool,
}

#[derive(Serialize)]
struct Holder {
    name: String,
    /// Lets someone else be the first.
    resets: String,
    question: String,
}

#[derive(Serialize)]
struct Form {
    title: String,
    saves: String,
    /// Gives one more floor.
    adds: String,
    /// What the form leaves out: a part that is off is sent as nothing.
    kept: String,
    name: String,
    emoji: String,
    description: String,
    figures: [Figure; 3],
    floors: Vec<String>,
    most_floors: usize,
    /// `Floors ({count}/10)`: the page's script counts, and sums the next one.
    floors_title: String,
    totals: String,
    bosses: Vec<Offer>,
    chest: Prizes,
    has_first_clear: bool,
    first_clear: Prizes,
    offered: Offered,
    is_on: bool,
    emojis: Emojis,
}

/// A boss, and what the script sums.
#[derive(Default, Serialize)]
struct Offer {
    name: String,
    label: String,
    level: i64,
    health: i64,
    xp: i64,
    coins: i64,
}

impl DungeonsTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(dungeons::read(
                known.visit.engine(),
                known.visit.member.clone(),
                known.visit.request_to("/economy/dungeons")
            )),
            form_choices::roles(known.visit),
        );
        let answer = answer?;
        let roles = roles.unwrap_or_default();
        let has_room = answer.dungeons.len() < answer.limits.dungeons_max;
        let may_add = known.may_manage && has_room && !answer.bosses.is_empty();
        let edited = known
            .asked
            .edit
            .as_deref()
            .filter(|_| known.may_manage)
            .and_then(|id| answer.dungeons.iter().find(|dungeon| dungeon.id == id));
        let is_written = edited.is_some() || (may_add && known.asked.new.is_some());
        let dungeons = answer
            .dungeons
            .iter()
            .map(|dungeon| Card::of(dungeon, &roles, known))
            .collect();
        let form = if is_written {
            Some(Form::of(edited, &answer, roles, known).await)
        } else {
            None
        };
        Some(Self {
            dungeons,
            has_bosses: !answer.bosses.is_empty(),
            may_add,
            form,
        })
    }
}

impl Dungeon {
    fn chest(&self) -> Prize {
        Prize {
            coins: self.completion_coins,
            xp: self.completion_xp,
            item: self.completion_item_name.clone(),
            title: self.completion_title_id.clone(),
            role: self.completion_role_id.clone(),
        }
    }

    fn first_clear(&self) -> Prize {
        Prize {
            coins: self.first_clear_coins,
            xp: self.first_clear_xp,
            item: self.first_clear_item_name.clone(),
            title: self.first_clear_title_id.clone(),
            role: self.first_clear_role_id.clone(),
        }
    }
}

fn level_label(level: i64) -> String {
    text_with("eco_dungeon_level_short", &[("level", &level.to_string())])
}

fn missing(boss: &str) -> String {
    text_with("eco_dungeon_floor_missing", &[("name", boss)])
}

impl Card {
    fn of(dungeon: &Dungeon, roles: &[Choice], known: &Known) -> Self {
        let address = format!("{}/dungeons/{}", known.home, dungeon.id);
        let wait = if dungeon.cooldown_hours > 0 {
            text_with(
                "eco_dungeon_cooldown_value",
                &[("hours", &dungeon.cooldown_hours.to_string())],
            )
        } else {
            text("eco_dungeon_cooldown_none")
        };
        let facts = |prize: Prize, title: &Option<Named>| {
            let title = title.as_ref().map(|title| title.name.as_str());
            prize.facts(&text("eco_dungeon_rpg_xp"), title, roles, known)
        };
        Self {
            emoji: pieces(&dungeon.emoji),
            name: dungeon.name.clone(),
            description: dungeon.description.clone(),
            is_on: dungeon.enabled,
            switches: address.clone(),
            is_broken: dungeon.floors.iter().any(|floor| !floor.found),
            floors: dungeon.floors.iter().map(Row::of).collect(),
            needs: [
                Fact::of("lock", level_label(dungeon.level_required)),
                Fact::of("zap", number(dungeon.energy_cost)),
                Fact::of("clock", wait),
            ],
            chest: facts(dungeon.chest(), &dungeon.completion_title),
            first_clear: facts(dungeon.first_clear(), &dungeon.first_clear_title),
            winner: dungeon.first_clear.as_ref().map(|winner| Holder {
                name: winner
                    .display_name
                    .as_ref()
                    .unwrap_or(&winner.user_id)
                    .clone(),
                resets: format!("{address}/forget-first"),
                question: format!(
                    "{}\n\n{}",
                    text("eco_dungeon_first_clear_reset_confirm"),
                    text("eco_dungeon_first_clear_reset_confirm_desc")
                ),
            }),
            stats: text_with(
                "eco_dungeon_stats",
                &[
                    ("runs", &number(dungeon.runs)),
                    ("completions", &number(dungeon.completions)),
                    ("defeats", &number(dungeon.defeats)),
                ],
            ),
            edit: format!("{}?edit={}", known.address, dungeon.id),
            delete: format!("{address}/delete"),
            question: format!(
                "{}\n\n{}",
                text_with("eco_dungeon_delete_confirm", &[("name", &dungeon.name)]),
                text("eco_dungeon_delete_confirm_desc")
            ),
        }
    }
}

impl Row {
    fn of(floor: &Floor) -> Self {
        Self {
            emoji: pieces(floor.emoji.as_deref().unwrap_or_default()),
            name: if floor.found {
                floor.boss_name.clone()
            } else {
                missing(&floor.boss_name)
            },
            level: level_label(floor.level.unwrap_or_default()),
            is_exclusive: floor.boss_enabled == Some(false),
            is_missing: !floor.found,
        }
    }
}

impl Form {
    async fn of(
        edited: Option<&Dungeon>,
        answer: &Answer,
        roles: Vec<Choice>,
        known: &Known<'_>,
    ) -> Self {
        let chest = edited.map(Dungeon::chest).unwrap_or_default();
        let first_clear = edited.map(Dungeon::first_clear).unwrap_or_default();
        let titles = titles::saved(known.visit).await;
        let offered = Offered::of(&[&chest, &first_clear], &titles, roles, known).await;
        let xp = || text("eco_dungeon_rpg_xp");
        let mut kept = json!({
            "firstClearCoins": 0,
            "firstClearXp": 0,
            "firstClearItemName": null,
            "firstClearTitleId": null,
            "firstClearRoleId": null,
        });
        if let Some(dungeon) = edited {
            kept["id"] = json!(dungeon.id);
        }
        let floors = edited.map_or_else(Vec::new, |dungeon| dungeon.boss_names.clone());
        let mut bosses: Vec<_> = answer.bosses.iter().map(Offer::of).collect();
        for name in &floors {
            if !bosses.iter().any(|boss| boss.name == *name) {
                bosses.push(Offer {
                    name: name.clone(),
                    label: missing(name),
                    ..Offer::default()
                });
            }
        }
        let most_floors = answer.limits.floors_max.min(MOST_FLOORS);
        Self {
            title: text(if edited.is_some() {
                "eco_dungeon_modal_edit"
            } else {
                "eco_dungeon_modal_new"
            }),
            saves: format!("{}/dungeons/save", known.home),
            adds: known.adds("dungeons", edited.map(|dungeon| dungeon.id.as_str())),
            kept: kept.to_string(),
            name: edited
                .map(|dungeon| dungeon.name.clone())
                .unwrap_or_default(),
            emoji: edited.map_or_else(|| "🏰".to_owned(), |dungeon| dungeon.emoji.clone()),
            description: edited
                .map(|dungeon| dungeon.description.clone())
                .unwrap_or_default(),
            figures: [
                Figure::of(
                    "levelRequired",
                    "eco_dungeon_field_level",
                    edited.map_or(1, |dungeon| dungeon.level_required),
                    LEVEL,
                ),
                Figure::of(
                    "energyCost",
                    "eco_dungeon_field_energy",
                    edited.map_or(40, |dungeon| dungeon.energy_cost),
                    ENERGY,
                ),
                Figure::of(
                    "cooldownHours",
                    "eco_dungeon_field_cooldown",
                    edited.map_or(24, |dungeon| dungeon.cooldown_hours),
                    WAIT,
                )
                .hinted("eco_dungeon_field_cooldown_hint"),
            ],
            floors,
            most_floors,
            floors_title: text_with(
                "eco_dungeon_floors_title",
                &[("max", &most_floors.to_string())],
            ),
            totals: text_with(
                "eco_dungeon_totals",
                &[("currency", &known.config.currency_name)],
            ),
            bosses,
            chest: Prizes::of(&chest, &CHEST, xp(), known),
            has_first_clear: !first_clear.is_empty(),
            first_clear: Prizes::of(&first_clear, &FIRST_CLEAR, xp(), known),
            offered,
            is_on: edited.is_none_or(|dungeon| dungeon.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

impl Offer {
    fn of(boss: &Boss) -> Self {
        let mut label = format!(
            "{} {} · {} · {}",
            without_custom_emoji(&boss.emoji),
            boss.name,
            level_label(boss.level),
            text_with("eco_dungeon_boss_hp", &[("hp", &number(boss.health))]),
        );
        if !boss.enabled {
            label.push_str(" · ");
            label.push_str(&text("eco_dungeon_boss_exclusive"));
        }
        Self {
            name: boss.name.clone(),
            label: label.trim().to_owned(),
            level: boss.level,
            health: boss.health,
            xp: boss.xp_reward,
            coins: boss.coin_reward,
        }
    }
}
