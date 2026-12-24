//! `POST …/channels-management/temp-voice/{channel_id}/reserve`: the role a voice
//! channel a member opened is kept for. By hand: the bot applies it on Discord.
use runique::prelude::*;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ReservedOpenChannel {
    pub form: Forms,
}

impl ReservedOpenChannel {
    pub const NAME: &'static str = "reserved_open_channel";

    /// `None`: open to all.
    pub fn role_id(&self) -> Option<String> {
        self.cleaned::<String>("role_id")
            .filter(|id| !id.is_empty())
    }
}

impl FormAccess for ReservedOpenChannel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // The page draws the list itself.
        form.field(&HiddenField::new("role_id"));
    }
}

impl RuniqueForm for ReservedOpenChannel {}
