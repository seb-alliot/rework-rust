//! `POST /dashboard/{guild_id}/security/filters/nicknames/settings/{change}`: a
//! nickname always let through, a member never checked. Each one goes in a list
//! of the server: the forms are written by hand. The bot, which saves them, says
//! what it refuses.
use runique::{prelude::*, translation::t};

/// The longest nickname of Discord.
const LONGEST_NICKNAME: &str = "32";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AllowedNickname {
    pub form: Forms,
}

impl AllowedNickname {
    pub const NAME: &'static str = "allowed_nickname";

    pub fn nickname(&self) -> String {
        self.cleaned("nickname").unwrap_or_default()
    }
}

impl FormAccess for AllowedNickname {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        let ask = t("dashboard.nm_nick_placeholder");
        form.field(&TextField::text("nickname"));
        // `data-not-among`: a nickname already shown isn't sent.
        form.field_placeholder("nickname", &ask)
            .field_attr("nickname", "required", "")
            .field_attr("nickname", "maxlength", LONGEST_NICKNAME)
            .field_attr("nickname", "autocomplete", "off")
            .field_attr("nickname", "aria-label", &ask)
            .field_attr("nickname", "data-not-among", "#allowed-nicknames li input")
            .field_attr("nickname", "data-already", &t("dashboard.nm_nick_exists"));
    }
}

#[async_trait]
impl RuniqueForm for AllowedNickname {}

/// The page looks for the member (`member_search`), and sends their id.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ExemptMember {
    pub form: Forms,
}

impl ExemptMember {
    pub const NAME: &'static str = "exempt_member";

    pub fn member_id(&self) -> String {
        self.cleaned("member").unwrap_or_default()
    }
}

impl FormAccess for ExemptMember {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&HiddenField::new("member"));
    }
}

#[async_trait]
impl RuniqueForm for ExemptMember {}
