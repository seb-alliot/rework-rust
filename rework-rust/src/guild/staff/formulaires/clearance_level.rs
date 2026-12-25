//! `POST /dashboard/{guild_id}/staff-management/new/level` and `…/levels/{level_id}`: how
//! far a member of the staff is trusted. `guild::staff::clearance_levels` saves it, gives
//! its rank to a new level sent without one, and holds its own route to the same rules.
use std::ops::RangeInclusive;

use runique::{prelude::*, translation::t};

use base::common::web::sent_values::{cut_text, length};
use entities_team::staff_clearance_level::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page, refuse_saying,
    sent_columns::{as_typed, make_whole, words_or_none},
    settings_parts::field_text,
};

const LONGEST_NAME: usize = 50;
const LONGEST_COLOR: usize = 32;

const NAMED: &str = "name";
const COLOR: &str = "color";
const RANK: &str = "rank";

#[form(schema = staff_clearance_level, fields = [name, color, rank])]
pub struct ClearanceLevel;

impl ClearanceLevel {
    pub const NAME: &'static str = "level";
    pub const RANKS: RangeInclusive<i32> = 0..=1000;

    /// Brings its rank back to a whole number. After `request.form`.
    pub fn with_whole_rank(&mut self) {
        make_whole(self.forms_mut(), &[RANK]);
    }

    /// Why a level can't be called `name`.
    pub fn check_name(name: &str) -> Result<(), String> {
        if name.is_empty() {
            Err(t("bot.x9_clearance_err_name_required").into_owned())
        } else if length(name) > LONGEST_NAME {
            let most = LONGEST_NAME.to_string();
            Err(t("bot.x9_clearance_err_name_long").replace("{max}", &most))
        } else {
            Ok(())
        }
    }

    /// The color `sent`, none for an empty one.
    pub fn color_in(sent: &str) -> Option<String> {
        let color = cut_text(sent, LONGEST_COLOR);
        (!color.is_empty()).then(|| color.to_string())
    }

    /// What the form writes, once it is valid. The rank stays out when it is empty.
    pub fn changes(&self) -> ActiveModel {
        let form = self.forms();
        let rank = self.cleaned::<i32>(RANK);
        ActiveModel {
            name: Set(field_text(form, NAMED).to_string()),
            color: Set(words_or_none(form, COLOR)),
            rank: rank.map_or(NotSet, Set),
            ..<ActiveModel as Default>::default()
        }
    }
}

#[async_trait]
impl RuniqueForm for ClearanceLevel {
    fn customize(form: &mut Forms) {
        as_typed(form, &[NAMED, COLOR]);
        form.field_required(RANK, false);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(self.forms(), name).to_string();
        match name {
            NAMED => {
                if let Err(why) = Self::check_name(&sent) {
                    return refuse_saying(self.forms_mut(), name, why);
                }
            }
            COLOR => {
                self.add_value(name, &Self::color_in(&sent).unwrap_or_default());
            }
            RANK => {
                if let Some(rank) = self.cleaned::<i32>(name) {
                    let rank = rank.clamp(*Self::RANKS.start(), *Self::RANKS.end());
                    self.add_value(name, &rank.to_string());
                }
            }
            _ => {}
        }
        true
    }
}
