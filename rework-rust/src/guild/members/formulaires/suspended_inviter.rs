//! `POST /dashboard/{guild_id}/invitations/inviters/suspend`: a member who may no
//! longer bring anyone. The bot writes it, and removes those they brought.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::writing::format::is_discord_id;
use entities_measures::suspended_inviter;
use form_shared::leave_labels_to_page;

const USER: &str = "user_id";
const CASCADE: &str = "cascade";

#[form(schema = suspended_inviter, fields = [user_id, user_tag, reason])]
pub struct SuspendedInviter;

impl SuspendedInviter {
    pub const NAME: &'static str = "suspended_inviter";

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        json!({
            "userId": self.cleaned::<String>(USER),
            "userTag": self.cleaned::<String>("user_tag"),
            "reason": self.cleaned::<String>("reason"),
            "cascade": self.cleaned::<bool>(CASCADE).unwrap_or_default(),
        })
    }
}

#[async_trait]
impl RuniqueForm for SuspendedInviter {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        let text = |name: &str| t(&format!("dashboard.{name}")).into_owned();
        if let Some(user) = form.field_mut(USER) {
            user.set_required(true, Some(&text("iv_user_id_required")));
        }
        for (name, label) in [
            (USER, "iv_user_id_placeholder"),
            ("user_tag", "iv_user_tag_placeholder"),
            ("reason", "iv_suspend_reason_placeholder"),
        ] {
            form.field_placeholder(name, &text(label))
                .field_attr(name, "aria-label", &text(label));
        }
        form.field_attr(USER, "inputmode", "numeric");
        // Drawn by the page, in its label.
        form.field(&BooleanField::new(CASCADE));
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let user = self.cleaned::<String>(USER).unwrap_or_default();
        if is_discord_id(&user) {
            return Ok(());
        }
        let why = t("api.member_identifier_invalid").into_owned();
        Err(StrMap::from([(USER.to_string(), why)]))
    }
}
