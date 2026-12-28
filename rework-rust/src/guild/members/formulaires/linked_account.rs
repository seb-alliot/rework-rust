//! `POST /api/dashboard/guilds/{guild_id}/members/{user_id}/link`: tells that
//! two accounts are of the same person (`guild::members::double_accounts::pairing`).
use runique::{prelude::*, translation::t};

use super::pair::{FIRST, SECOND, sort};
use entities_sanctions::linked_account;
use form_shared::{leave_labels_to_page, name_field_as};

/// The reason kept when none is given.
pub fn usual_reason() -> String {
    t("defaults.link_reason").into_owned()
}

#[form(schema = linked_account, fields = [user2_id, reason, user1_id])]
pub struct LinkedAccount;

impl LinkedAccount {
    pub const NAME: &'static str = "link";

    /// Says whose account it is linked to: the address names them.
    pub fn of_member(&mut self, user_id: &str) {
        self.add_value(FIRST, user_id);
    }

    /// The account written, which `clean` may have put first, with the reason.
    pub fn sent_to(&self, user_id: &str) -> (String, String) {
        let [first, second, reason] =
            [FIRST, SECOND, "reason"].map(|name| self.cleaned::<String>(name).unwrap_or_default());
        (if first == user_id { second } else { first }, reason)
    }
}

#[async_trait]
impl RuniqueForm for LinkedAccount {
    fn customize(form: &mut Forms) {
        form.field(&HiddenField::new(FIRST));
        leave_labels_to_page(form);
        name_field_as(form, SECOND, "targetAccountId");
        if let Some(other) = form.field_mut(SECOND) {
            other.set_required(true, Some(&t("api.link_target_missing")));
        }
        form.field_placeholder(SECOND, "123456789012345678")
            .field_attr(SECOND, "inputmode", "numeric")
            .field_attr(SECOND, "autocomplete", "off")
            .field_placeholder("reason", &t("dashboard.mcm_link_reason_placeholder"))
            .field_attr("reason", "autocomplete", "off");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == "reason" && self.cleaned::<String>(name).is_none() {
            self.add_value(name, &usual_reason());
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.cleaned::<String>(FIRST) == self.cleaned::<String>(SECOND) {
            let why = t("api.link_same_account").into_owned();
            return Err(StrMap::from([(SECOND.to_string(), why)]));
        }
        sort(self)
    }
}
