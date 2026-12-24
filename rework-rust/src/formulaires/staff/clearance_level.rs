//! `POST /api/dashboard/guilds/{guild_id}/staff/clearance-levels` and
//! `PATCH /api/dashboard/guilds/{guild_id}/staff/clearance-levels/{level_id}`:
//! how far a member of the staff is trusted
//! (`guild::staff::clearance_levels::add`,
//! `guild::staff::clearance_levels::change`). The route gives `guild_id`, and
//! the rank of a new level sent without one.
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::{cut, length},
    entities::staff_clearance_level,
    formulaires::shared::{leave_labels_to_page, refuse_saying},
};

const LONGEST_NAME: usize = 50;
const LONGEST_COLOR: usize = 32;
const HIGHEST_RANK: i32 = 1000;

#[form(schema = staff_clearance_level, fields = [name, color, rank])]
pub struct ClearanceLevel;

impl ClearanceLevel {
    pub const NAME: &'static str = "level";
}

#[async_trait]
impl RuniqueForm for ClearanceLevel {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        if let Some(name) = form.field_mut("name") {
            let why = t("bot.x9_clearance_err_name_required");
            name.set_required(true, Some(why.as_ref()));
        }
        form.field_required("rank", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "name" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                if length(&sent) > LONGEST_NAME {
                    let most = LONGEST_NAME.to_string();
                    let why = t("bot.x9_clearance_err_name_long").replace("{max}", &most);
                    return refuse_saying(&mut self.form, name, why);
                }
            }
            "color" => {
                let color = self.cleaned::<String>(name).unwrap_or_default();
                self.add_value(name, cut(&color, LONGEST_COLOR));
            }
            "rank" => {
                let rank = self.cleaned::<i32>(name).unwrap_or_default();
                self.add_value(name, &rank.clamp(0, HIGHEST_RANK).to_string());
            }
            _ => {}
        }
        true
    }
}
