//! `POST /api/dashboard/guilds/{guild_id}/leveling/rewards`: the role a level
//! gives (`guild::leveling::role_rewards::add`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::level_role_reward,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const INCOMPLETE: &str = "api.level_reward_incomplete";

#[form(schema = level_role_reward, fields = [level, role_id])]
pub struct RoleReward;

impl RoleReward {
    pub const NAME: &'static str = "reward";
}

#[async_trait]
impl RuniqueForm for RoleReward {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["level", "role_id"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(INCOMPLETE)));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "level" && self.cleaned::<i32>(name) == Some(0) {
            return refuse(self.forms_mut(), name, INCOMPLETE);
        }
        true
    }
}
