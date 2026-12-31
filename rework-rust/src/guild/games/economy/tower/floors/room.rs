//! A room of a floor, read as the bot does.
use runique::prelude::{Serialize, serde_json::Value};

use super::{
    Why,
    drawing_rules::{
        CAPTIVES, CHESTS, EVENTS, LONGEST_FOE, MECHANICS, MOST_OFFERS, MOST_TRAITS, ROOMS, TRAITS,
        WITH_FOE, WITH_KEY, chosen,
    },
    reason_text,
};
use crate::formulaires::towers::tower_settings::OFFERS;
use base_writing::sent_values::{clamped, cut_text, number, text};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub x: i32,
    pub y: i32,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub foe: Option<String>,
    pub chest: &'static str,
    pub heal_percent: i32,
    pub offers: Vec<&'static str>,
    pub price_percent: i32,
    pub traits: Vec<&'static str>,
    pub power_percent: i32,
    pub power_reward: bool,
    pub waves: i32,
    pub trial_reward: bool,
    pub collapse_steps: i32,
    pub toll_gold: i32,
    pub wander_radius: i32,
    pub captive: &'static str,
    pub mechanic: &'static str,
    pub event: &'static str,
    #[serde(rename = "key")]
    pub has_key: bool,
}

/// The one of `known` that `sent` names.
fn known_among(sent: &Value, known: &[&'static str]) -> Option<&'static str> {
    let sent = sent.as_str()?;
    known.iter().copied().find(|known| *known == sent)
}

impl Room {
    pub(super) fn of(sent: &Value) -> Result<Self, Why> {
        if !sent.is_object() {
            return Err(reason_text("api.tower_room_invalid"));
        }
        let kind = sent.get("type").and_then(Value::as_str);
        let Some(kind) = ROOMS.into_iter().find(|known| Some(*known) == kind) else {
            return Err(reason_text("api.tower_room_unknown"));
        };
        let place = |key: &str| {
            let at = number(sent.get(key))?;
            // Far out of any floor is as wrong as between two squares.
            (at.fract() == 0.0 && at.abs() <= 1000.0).then_some(at as i32)
        };
        let (Some(x), Some(y)) = (place("x"), place("y")) else {
            return Err(reason_text("api.tower_room_place_invalid"));
        };

        let has_foe = WITH_FOE.contains(&kind);
        let is_trial = kind == "TRIAL";
        let has_power = has_foe || is_trial || kind == "AMBUSH";
        let is_on = |key: &str| sent.get(key) == Some(&Value::Bool(true));
        let has_key = WITH_KEY.contains(&kind) && is_on("key");
        let whole = |key: &str, limits, usual| clamped(sent.get(key), limits, usual);
        let listed = |key: &str| sent.get(key).and_then(Value::as_array);

        let foe = cut_text(text(sent.get("foe")), LONGEST_FOE);
        let offers: Vec<&'static str> = match listed("offers") {
            Some(sent) => sent
                .iter()
                .filter_map(|offer| known_among(offer, &OFFERS))
                .take(MOST_OFFERS)
                .collect(),
            None => OFFERS.to_vec(),
        };
        if kind == "MERCHANT" && offers.is_empty() {
            return Err(reason_text("api.tower_merchant_empty"));
        }
        let mut traits: Vec<&'static str> = Vec::new();
        if has_foe || kind == "AMBUSH" {
            let sent = listed("traits").into_iter().flatten();
            for name in sent.filter_map(|name| known_among(name, &TRAITS)) {
                if !traits.contains(&name) && traits.len() < MOST_TRAITS {
                    traits.push(name);
                }
            }
        }
        Ok(Self {
            id: format!("{x}-{y}"),
            x,
            y,
            kind,
            foe: (has_foe && !foe.is_empty()).then(|| foe.to_string()),
            chest: chosen(sent.get("chest"), &CHESTS),
            heal_percent: whole("healPercent", 5..=100, 35),
            offers,
            price_percent: whole("pricePercent", 10..=500, 100),
            traits,
            power_percent: if has_power {
                whole("powerPercent", 50..=300, 100)
            } else {
                100
            },
            power_reward: has_power && is_on("powerReward"),
            waves: if is_trial {
                whole("waves", 2..=5, 3)
            } else {
                3
            },
            trial_reward: is_trial && sent.get("trialReward") != Some(&Value::Bool(false)),
            collapse_steps: whole("collapseSteps", 3..=40, 10),
            toll_gold: whole("tollGold", 1..=10_000, 60),
            wander_radius: whole("wanderRadius", 1..=6, 3),
            captive: chosen(sent.get("captive"), &CAPTIVES),
            mechanic: chosen(sent.get("mechanic"), &MECHANICS),
            event: chosen(sent.get("event"), &EVENTS),
            has_key,
        })
    }

    /// The squares the room holds.
    pub(super) fn squares(&self) -> Vec<(i32, i32)> {
        let (x, y) = (self.x, self.y);
        if self.kind == "BOSS" {
            vec![(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
        } else {
            vec![(x, y)]
        }
    }
}
