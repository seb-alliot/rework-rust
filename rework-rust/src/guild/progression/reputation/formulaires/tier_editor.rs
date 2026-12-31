//! The roles the points bring, and where they are announced:
//! `POST /dashboard/{guild_id}/reputation/roles`. The channel is one of the settings; the
//! tiers are lines of `reputation_tier`, replaced all at once by
//! `guild::reputation::settings::change`.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use base_web::response::Failure;
use base_writing::{format::is_discord_id, sent_values::whole_in};
use entities_progression::reputation_config::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page, name_field_as,
    role_tier_lines::{MOST_TIERS, add_tier_lines, tiers_sent},
    sent_columns::as_typed,
    settings_parts::id_sent,
};

const CHANNEL: &str = "announce_channel_id";
const THRESHOLDS: RangeInclusive<i32> = 1..=100_000;

#[form(schema = reputation_config, fields = [announce_channel_id])]
pub struct TierEditor;

impl RuniqueForm for TierEditor {
    fn customize(form: &mut Forms) {
        add_tier_lines(form);
        as_typed(form, &[CHANNEL]);
        leave_labels_to_page(form);
        name_field_as(form, CHANNEL, "announceChannelId");
    }
}

/// The tiers sent, from the lowest: a threshold and the role it brings.
fn tiers_in(sent: &Value) -> Result<Vec<(i32, String)>, Failure> {
    let sent = sent
        .as_array()
        .ok_or_else(|| Failure::wrong("api.reputation_tiers_not_list"))?;
    if sent.len() > MOST_TIERS {
        let most = MOST_TIERS.to_string();
        return Err(Failure::wrong_saying(&tf(
            "api.reputation_tiers_too_many",
            &[&most],
        )));
    }
    let mut tiers: Vec<(i32, String)> = Vec::with_capacity(sent.len());
    for tier in sent {
        let Some(threshold) = tier
            .get("threshold")
            .and_then(|sent| whole_in(sent, &THRESHOLDS))
        else {
            let (least, most) = (THRESHOLDS.start().to_string(), THRESHOLDS.end().to_string());
            let why = tf("api.reputation_threshold_invalid", &[&least, &most]);
            return Err(Failure::wrong_saying(&why));
        };
        let role_id = tier.get("roleId").and_then(Value::as_str);
        let role_id = role_id.map(str::trim).filter(|id| is_discord_id(id));
        let role_id = role_id.ok_or_else(|| Failure::wrong("api.reputation_tier_without_role"))?;
        tiers.push((threshold, role_id.to_string()));
    }
    let thresholds: HashSet<i32> = tiers.iter().map(|(threshold, _)| *threshold).collect();
    if thresholds.len() < tiers.len() {
        return Err(Failure::wrong("api.reputation_threshold_twice"));
    }
    let roles: HashSet<&str> = tiers.iter().map(|(_, role_id)| role_id.as_str()).collect();
    if roles.len() < tiers.len() {
        return Err(Failure::wrong("api.reputation_role_twice"));
    }
    tiers.sort_by_key(|(threshold, _)| *threshold);
    Ok(tiers)
}

impl TierEditor {
    pub const NAME: &'static str = "reputation_tiers";

    /// The channel, and the tiers when they changed.
    pub fn body(&self) -> Value {
        let mut body = json!({ "announceChannelId": id_sent(&self.form, CHANNEL) });
        if let Some(tiers) = tiers_sent(&self.form) {
            body["tiers"] = tiers;
        }
        body
    }

    /// Puts the channel `sent` in `row`, and gives the tiers when it names them.
    pub fn read(
        sent: &Value,
        row: &mut ActiveModel,
    ) -> Result<Option<Vec<(i32, String)>>, Failure> {
        if let Some(sent) = sent.get("announceChannelId") {
            let channel_id = sent.as_str().map(str::trim).filter(|id| is_discord_id(id));
            if channel_id.is_none() && !sent.is_null() {
                return Err(Failure::wrong("api.reputation_channel_invalid"));
            }
            row.announce_channel_id = Set(channel_id.map(str::to_string));
        }
        sent.get("tiers").map(tiers_in).transpose()
    }
}
