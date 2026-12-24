//! `POST /dashboard/{guild_id}/members/{user_id}/case/actions`: a warning, a
//! timeout, a kick or a ban from the file of a member. The bot does it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

const KIND: &str = "type";
const REASON: &str = "reason";
const LASTS: &str = "durationMs";
const TIMEOUT: &str = "TIMEOUT";
const KINDS: [&str; 4] = ["WARN", TIMEOUT, "KICK", "BAN"];
/// How long a timeout lasts, in milliseconds: from half an hour to 28 days.
const DURATIONS: [&str; 5] = ["1800000", "3600000", "86400000", "604800000", "2419200000"];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MemberAction {
    pub form: Forms,
}

impl MemberAction {
    pub const NAME: &'static str = "member_action";

    pub fn kind(&self) -> String {
        self.cleaned::<String>(KIND).unwrap_or_default()
    }

    /// What the bot is sent. Without a reason, the usual one is kept.
    pub fn body(&self) -> Value {
        let kind = self.kind();
        let reason = self.cleaned::<String>(REASON).unwrap_or_default();
        let reason = match reason.trim() {
            "" => t("dashboard.mcm_default_reason").into_owned(),
            given => given.to_string(),
        };
        let mut body = json!({ "type": kind, "reason": reason });
        if kind == TIMEOUT {
            body[LASTS] = json!(self.cleaned::<i64>(LASTS));
        }
        body
    }
}

impl FormAccess for MemberAction {
    impl_form_access!();

    // Drawn by the page: `components/member_case/dialogs.html`.
    fn register_fields(form: &mut Forms) {
        let choices = |name: &str, values: &[&str]| {
            values.iter().fold(ChoiceField::new(name), |field, value| {
                field.add_choice(value, value)
            })
        };
        let mut kind = choices(KIND, &KINDS);
        kind.set_required(true, None);
        form.field(&kind);
        form.field(&TextField::plaintext(REASON));
        form.field(&choices(LASTS, &DURATIONS));
    }
}

#[async_trait]
impl RuniqueForm for MemberAction {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.kind() == TIMEOUT && self.cleaned::<i64>(LASTS).is_none() {
            let why = t("api.payload_invalid").into_owned();
            return Err(StrMap::from([(LASTS.to_string(), why)]));
        }
        Ok(())
    }
}
