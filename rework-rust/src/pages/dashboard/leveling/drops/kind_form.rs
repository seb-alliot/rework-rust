//! One kind of drop, as its tab shows it.
use runique::prelude::serde_json::{Value as Json, json};
use runique::prelude::*;

use super::{
    rules::{self, ACTIVITY_OFF, ITEM, Range},
    saved::{GameItem, Kind, Mode, Outcomes},
    steps::{self, Slider},
};
use crate::formulaires::drops::item_field;
use crate::pages::dashboard::{
    configuration::modules::name_of,
    layout::page_frame::Overview,
    shared::{
        discord_text::{Piece, pieces},
        form_choices::{Choice, keeping},
        translated_texts::{text, text_with},
    },
};

/// The kinds in the order of their tabs: key, name, what it gives, icon.
pub const SHOWN: [(&str, &str, &str, &str); 5] = [
    ("XP", "drop_tab_xp", "drop_type_desc_xp", "star"),
    (
        "RPG_XP",
        "drop_tab_rpg_xp",
        "drop_type_desc_rpg_xp",
        "sparkles",
    ),
    (
        "CLAN_POINTS",
        "drop_tab_clan_points",
        "drop_type_desc_clan_points",
        "shield",
    ),
    ("COINS", "drop_tab_coins", "drop_type_desc_coins", "coins"),
    (
        "RPG_ITEM",
        "drop_tab_rpg_item",
        "drop_type_desc_rpg_item",
        "package",
    ),
];

/// The ways to claim: key in an answer, key in the settings, name.
pub const MODES: [(&str, &str, &str); 3] = [
    ("FIRST", "first", "drop_mode_first_title"),
    ("RACE", "race", "drop_mode_race_title"),
    ("WINDOW", "window", "drop_mode_window_title"),
];

/// The name of a kind, or its key for one the page doesn't know.
pub fn kind_name(kind: &str) -> String {
    SHOWN
        .iter()
        .find(|(key, ..)| *key == kind)
        .map_or_else(|| kind.to_owned(), |&(_, name, ..)| text(name))
}

/// The same for a way to claim.
pub fn mode_name(mode: &str) -> String {
    MODES
        .iter()
        .find(|(key, ..)| *key == mode)
        .map_or_else(|| mode.to_owned(), |&(.., name)| text(name))
}

#[derive(Serialize)]
pub struct KindForm {
    kind: &'static str,
    label: String,
    description: String,
    icon: &'static str,
    is_on: bool,
    /// Why nothing of this kind falls while the module of its resource is off.
    module_off: Option<String>,
    channels: Vec<Choice>,
    channel_id: String,
    interval: i64,
    interval_range: Range,
    interval_presets: String,
    activity: Wait,
    amounts: Range,
    modes: Vec<ModeCard>,
    pool: Option<Pool>,
    /// What the script reads to tell what the bot will do of the kind.
    state: Json,
}

/// The drop waits for its channel to be lively.
#[derive(Serialize)]
struct Wait {
    is_on: bool,
    messages: i64,
    messages_range: Range,
    window: i64,
    window_range: Range,
    window_presets: String,
    slider: Slider,
    /// The notch of the slider a wait just turned on starts at, counted from
    /// one.
    usual_step: usize,
}

#[derive(Serialize)]
struct ModeCard {
    key: &'static str,
    title: String,
    description: String,
    is_on: bool,
    least: i64,
    most: i64,
    extra: Option<Extra>,
}

/// The field a way to claim has of its own.
#[derive(Serialize)]
struct Extra {
    /// As the bot names it: the script reads it.
    field: &'static str,
    label: String,
    hint: String,
    value: i64,
    range: Range,
    /// Usual durations, for a field of minutes.
    presets: String,
}

/// The items of the game that may fall.
#[derive(Serialize)]
struct Pool {
    groups: Vec<Rarity>,
    picked: Vec<Picked>,
    is_searched: bool,
    total: i64,
    least_weight: i64,
    /// What the shares must add up to.
    weight_total: i64,
    most: usize,
    full: String,
}

#[derive(Serialize)]
struct Rarity {
    label: String,
    items: Vec<Chip>,
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: String,
    /// As Discord writes it: the script shows it in the preview.
    emoji: String,
    drawn: Vec<Piece>,
    is_picked: bool,
}

/// As `drop_share` of `components/drops/kind_form.html` takes it.
#[derive(Serialize)]
pub struct Picked {
    /// The names of its two fields.
    id_field: String,
    weight_field: String,
    id: String,
    name: String,
    emoji: String,
    weight: i64,
    weight_range: Range,
    /// What a screen reader says of its field.
    weight_label: String,
}

/// What the kinds are shown with.
pub struct Known<'a> {
    pub state: &'a Overview,
    /// `None` when Discord doesn't answer.
    pub channels: Option<&'a [Choice]>,
    pub catalogue: &'a [GameItem],
    pub outcomes: &'a HashMap<String, Outcomes>,
}

impl KindForm {
    pub fn all(saved: &[Kind], known: &Known) -> Vec<Self> {
        SHOWN
            .iter()
            .map(|&shown| {
                let kind = saved.iter().find(|each| each.kind == shown.0);
                match kind {
                    Some(kind) => Self::of(kind, shown, known),
                    None => Self::of(&Kind::usual(shown.0), shown, known),
                }
            })
            .collect()
    }

    fn of(
        saved: &Kind,
        (kind, label, description, icon): (&'static str, &str, &str, &'static str),
        known: &Known,
    ) -> Self {
        let module = rules::module_of(kind);
        let is_module_on = known.state.is_on(module);
        let outcomes = known.outcomes.get(kind).copied().unwrap_or_default();
        let amounts = rules::amounts_of(kind);
        let messages = format!("{kind}-messages");
        let window = format!("{kind}-window");
        Self {
            kind,
            label: text(label),
            description: text(description),
            icon,
            is_on: saved.enabled,
            module_off: (!is_module_on).then(|| module_off(kind, module)),
            channels: keeping(
                known.channels.unwrap_or_default().to_vec(),
                &[&saved.channel_id],
                "#",
            ),
            channel_id: saved.channel_id.clone().unwrap_or_default(),
            interval: saved.interval_minutes,
            interval_range: rules::INTERVAL_MINUTES,
            interval_presets: rules::presets_within(
                &rules::INTERVAL_PRESETS,
                rules::INTERVAL_MINUTES,
            ),
            activity: Wait {
                is_on: saved.activity.min_messages != ACTIVITY_OFF,
                messages: saved.activity.min_messages,
                messages_range: rules::ACTIVITY_MESSAGES,
                window: saved.activity.window_minutes,
                window_range: rules::ACTIVITY_WINDOW_MINUTES,
                window_presets: rules::presets_within(
                    &rules::ACTIVITY_PRESETS,
                    rules::ACTIVITY_WINDOW_MINUTES,
                ),
                slider: steps::activity(&messages, &window),
                usual_step: rules::ACTIVITY_USUAL_STEP,
            },
            amounts,
            modes: vec![
                ModeCard::of("first", &saved.first, None),
                ModeCard::of(
                    "race",
                    &saved.race,
                    Some(Extra {
                        field: "race.winnerCount",
                        label: text("drop_race_winners_label"),
                        hint: String::new(),
                        value: saved.race.winner_count.unwrap_or(rules::USUAL_RACE_WINNERS),
                        range: rules::RACE_WINNERS,
                        presets: String::new(),
                    }),
                ),
                ModeCard::of(
                    "window",
                    &saved.window,
                    Some(Extra {
                        field: "window.durationMinutes",
                        label: text("drop_window_duration_label"),
                        hint: text("drop_min_open_hint"),
                        value: saved.window.duration_minutes.unwrap_or(rules::USUAL_WINDOW),
                        range: rules::WINDOW_MINUTES,
                        presets: rules::presets_within(
                            &rules::WINDOW_PRESETS,
                            rules::WINDOW_MINUTES,
                        ),
                    }),
                ),
            ],
            pool: (kind == ITEM).then(|| Pool::of(saved, known.catalogue)),
            state: json!({
                "label": text(label),
                "next": saved.next_drop_at,
                "isModuleOn": is_module_on,
                "moduleOff": module_off(kind, module),
                "closed": outcomes.closed,
                "unclaimed": outcomes.unclaimed,
            }),
        }
    }
}

fn module_off(kind: &str, module: &str) -> String {
    if kind == "CLAN_POINTS" {
        text("drop_clans_disabled_warning")
    } else {
        text_with(
            "drop_module_disabled_warning",
            &[("module", &name_of(module))],
        )
    }
}

impl ModeCard {
    fn of(key: &'static str, saved: &Mode, extra: Option<Extra>) -> Self {
        let (title, description) = match key {
            "race" => ("drop_mode_race_title", "drop_mode_race_desc"),
            "window" => ("drop_mode_window_title", "drop_mode_window_desc"),
            _ => ("drop_mode_first_title", "drop_mode_first_desc"),
        };
        Self {
            key,
            title: text(title),
            description: text(description),
            is_on: saved.enabled,
            least: saved.min_amount,
            most: saved.max_amount,
            extra,
        }
    }
}

impl Pool {
    fn of(saved: &Kind, catalogue: &[GameItem]) -> Self {
        let rank = |item: &GameItem| {
            let rarity = item.rarity.as_deref().unwrap_or(rules::RARITIES[0].0);
            rules::RARITIES
                .iter()
                .position(|(key, _)| *key == rarity)
                .unwrap_or(0)
        };
        let mut sorted: Vec<_> = catalogue.iter().collect();
        sorted.sort_by_cached_key(|item| (rank(item), item.name.to_lowercase()));

        // A rarity the page doesn't know keeps its own group, among the common ones.
        let mut groups: Vec<(String, Rarity)> = Vec::new();
        for item in sorted {
            let rarity = item.rarity.as_deref().unwrap_or(rules::RARITIES[0].0);
            let chip = Chip {
                id: item.id.clone(),
                name: item.name.clone(),
                emoji: item.emoji.clone(),
                drawn: pieces(&item.emoji),
                is_picked: saved.items.iter().any(|chance| chance.item_id == item.id),
            };
            match groups.last_mut() {
                Some((key, group)) if key.as_str() == rarity => group.items.push(chip),
                _ => groups.push((
                    rarity.to_owned(),
                    Rarity {
                        label: rarity_name(rarity),
                        items: vec![chip],
                    },
                )),
            }
        }

        let picked = saved.items.iter().enumerate().map(|(at, chance)| {
            let item = catalogue.iter().find(|item| item.id == chance.item_id);
            Picked::of(at, &chance.item_id, item, chance.weight)
        });
        Self {
            groups: groups.into_iter().map(|(_, group)| group).collect(),
            picked: picked.collect(),
            is_searched: catalogue.len() > rules::ITEM_SEARCH_FROM,
            total: saved.items.iter().map(|chance| chance.weight).sum(),
            least_weight: rules::ITEM_WEIGHT.min,
            weight_total: rules::ITEM_WEIGHT_TOTAL,
            most: rules::ITEM_POOL_MOST,
            full: text_with(
                "drop_item_pool_full",
                &[("max", &rules::ITEM_POOL_MOST.to_string())],
            ),
        }
    }
}

impl Picked {
    /// The line `at`. `item`: `None` for one the catalogue no longer has.
    pub fn of(at: usize, id: &str, item: Option<&GameItem>, weight: i64) -> Self {
        let name = item.map_or_else(|| text("drop_item_unknown"), |item| item.name.clone());
        Self {
            id_field: item_field(at, "id"),
            weight_field: item_field(at, "weight"),
            id: id.to_owned(),
            emoji: item.map(|item| item.emoji.clone()).unwrap_or_default(),
            weight,
            weight_range: rules::ITEM_WEIGHT,
            weight_label: text_with("drop_item_weight_label", &[("item", &name)]),
            name,
        }
    }
}

/// The name of a rarity, or its key for one the page doesn't know.
fn rarity_name(rarity: &str) -> String {
    rules::RARITIES
        .iter()
        .find(|(key, _)| *key == rarity)
        .map_or_else(|| rarity.to_owned(), |&(_, name)| text(name))
}
