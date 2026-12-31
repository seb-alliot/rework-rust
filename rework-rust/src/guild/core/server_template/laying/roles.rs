//! The roles the channels open to: made before them.
use runique::prelude::*;

use super::Laying;
use base_web::response::Failure;
use entities_servers::guild;

impl Laying<'_> {
    pub(super) async fn make_roles(&mut self) -> Result<(), Failure> {
        if self.has("role.member") {
            self.member_role = Some(self.role("role.member", None, None).await?);
        }
        if self.has("captcha.role") {
            let chosen = self.captcha.captcha_unverified_role_id.clone();
            self.unverified_role = Some(self.role("captcha.role", chosen, None).await?);
        }
        let settings = &self.settings;
        let chosen = [
            &settings.ticket_staff_role_id,
            &settings.base_staff_role_id,
            &settings.moderator_role_id,
        ];
        let chosen = chosen.into_iter().flatten().find(|id| !id.is_empty());
        let chosen = chosen.cloned();
        if self.has("role.staff") {
            let id = self.role("role.staff", chosen, Some(true)).await?;
            // The one the staff chose for either stays.
            let if_none = |chosen: &Option<String>| match chosen.as_deref() {
                None | Some("") => Set(Some(id.clone())),
                Some(_) => NotSet,
            };
            let changes = guild::ActiveModel {
                ticket_staff_role_id: if_none(&self.settings.ticket_staff_role_id),
                base_staff_role_id: if_none(&self.settings.base_staff_role_id),
                ..Default::default()
            };
            self.save(changes).await?;
            self.staff_role = Some(id);
        } else if let Some(id) = chosen {
            // Discord refuses a rule about a role removed since.
            self.staff_role = self.role_name(&id).await?.map(|_| id);
        }
        Ok(())
    }
}
