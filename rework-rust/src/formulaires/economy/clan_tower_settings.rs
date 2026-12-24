//! `POST /api/dashboard/guilds/{guild_id}/economy/tower/clan`: the settings of
//! the tower clans climb (`guild::economy::tower::clan_changes::write`).
//! `podiumPoints` and `milestones` go as JSON lists of three numbers.
use runique::prelude::{serde_json::json, *};

use super::tower_settings::AFTER;
use crate::{
    common::sent_values::cut,
    entities::rpg_clan_tower_config,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_NAME: usize = 40;

#[form(
    schema = rpg_clan_tower_config,
    fields = [
        enabled, name, floors_after, generated_fog, weekday, hour, duration_hours,
        points_per_floor, podium_points, milestones, announce_channel_id
    ]
)]
pub struct ClanTowerSettings;

impl ClanTowerSettings {
    pub const NAME: &'static str = "clan_tower";
}

fn is_channel_id(id: &str) -> bool {
    (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

#[async_trait]
impl RuniqueForm for ClanTowerSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, these stay as they are.
        for name in Self::fields().unwrap_or_default() {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let (least, most) = match name {
            "weekday" => (0, 6),
            "hour" => (0, 23),
            "duration_hours" => (24, 96),
            "points_per_floor" => (0, 1000),
            "name" | "floors_after" | "announce_channel_id" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                let kept = match name {
                    "name" => cut(&sent, LONGEST_NAME),
                    "floors_after" if !AFTER.contains(&sent.as_str()) => "",
                    "announce_channel_id" if !is_channel_id(&sent) => "",
                    _ => &sent,
                };
                self.add_value(name, kept);
                return true;
            }
            "podium_points" => {
                if let Some(mut points) = self.cleaned::<Vec<i32>>(name) {
                    points.resize(3, 0);
                    for points in &mut points {
                        *points = (*points).clamp(0, 100_000);
                    }
                    self.add_value(name, &json!(points).to_string());
                }
                return true;
            }
            // Milestones that don't go up are refused as a whole: they would
            // otherwise seem to be saved.
            "milestones" if !self.form.fields()[name].value().is_empty() => {
                let mut milestones = self.cleaned::<Vec<i32>>(name).unwrap_or_default();
                for milestone in &mut milestones {
                    *milestone = (*milestone).clamp(1, 10_000);
                }
                if milestones.len() != 3 || !milestones.is_sorted_by(|a, b| a < b) {
                    return refuse(self.forms_mut(), name, "api.tower_milestones_order");
                }
                self.add_value(name, &json!(milestones).to_string());
                return true;
            }
            _ => return true,
        };
        if let Some(number) = self.cleaned::<i32>(name) {
            self.add_value(name, &number.clamp(least, most).to_string());
        }
        true
    }
}
