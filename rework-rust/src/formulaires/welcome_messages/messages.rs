//! `POST /dashboard/{guild_id}/announcement/{tab}/save`: what is said to who arrives,
//! leaves or boosts, and the roles given alone. The bot writes them
//! (`PATCH /announcement`): it keeps the automatic roles in memory.
use runique::prelude::serde_json::{self, Map, Value, json};
use runique::prelude::*;

use super::as_written;
use form_shared::settings_parts::{field_text, id_sent, toggle, toggles_sent};

/// The fields of a form, by how each is sent.
struct Fields {
    toggles: &'static [&'static str],
    texts: &'static [&'static str],
    /// `null` when empty.
    may_be_none: &'static [&'static str],
    /// The drawing of its card, in JSON; empty for the usual card.
    card_design: Option<&'static str>,
}

impl Fields {
    fn register(&self, form: &mut Forms) {
        for name in self.toggles {
            toggle(form, name);
        }
        let texts = self.texts.iter().chain(self.may_be_none);
        for name in texts.chain(&self.card_design) {
            form.field(&TextField::plaintext(name));
        }
    }

    fn sent(&self, form: &Forms) -> Map<String, Value> {
        let mut sent = toggles_sent(form, self.toggles);
        for name in self.texts {
            sent.insert(ToString::to_string(name), json!(as_written(form, name)));
        }
        for name in self.may_be_none {
            sent.insert(ToString::to_string(name), id_sent(form, name));
        }
        if let Some(name) = self.card_design {
            sent.insert(name.to_string(), design_sent(form, name));
        }
        sent
    }
}

/// What can't be read goes as it is, for the bot's rules to refuse it.
fn design_sent(form: &Forms, name: &str) -> Value {
    match field_text(form, name) {
        "" => Value::Null,
        written => serde_json::from_str(written).unwrap_or_else(|_| json!(written)),
    }
}

macro_rules! welcome_form {
    ($(#[$said:meta])* $form:ident, $name:literal, $fields:expr) => {
        $(#[$said])*
        #[derive(Serialize, Debug, Clone)]
        #[serde(transparent)]
        pub struct $form {
            pub form: Forms,
        }

        impl $form {
            pub const NAME: &'static str = $name;
            const FIELDS: Fields = $fields;

            /// What the bot reads.
            pub fn body(&self) -> Map<String, Value> {
                Self::FIELDS.sent(&self.form)
            }
        }

        impl FormAccess for $form {
            impl_form_access!();

            // Drawn by the page: its lists keep what is saved, even gone from Discord.
            fn register_fields(form: &mut Forms) {
                Self::FIELDS.register(form);
            }
        }

        impl RuniqueForm for $form {}
    };
}

welcome_form!(
    /// `whole_body` adds the rows of its appearance.
    ArrivalMessage,
    "arrival_message",
    Fields {
        toggles: &[
            "welcomeEnabled",
            "welcomeImageEnabled",
            "welcomePingMember",
            "welcomeDeleteOnLeave",
        ],
        texts: &["welcomeMessage", "welcomeLayout", "welcomeCardBackground"],
        may_be_none: &["welcomeChannelId", "welcomeImageUrl"],
        card_design: Some("welcomeCardDesign"),
    }
);

welcome_form!(
    DepartureMessage,
    "departure_message",
    Fields {
        toggles: &["leaveEnabled", "leaveImageEnabled"],
        texts: &["leaveMessage"],
        may_be_none: &["leaveChannelId", "leaveImageUrl"],
        card_design: Some("leaveCardDesign"),
    }
);

welcome_form!(
    BoostMessage,
    "boost_message",
    Fields {
        toggles: &["boostEnabled", "boostImageEnabled"],
        texts: &["boostMessage"],
        may_be_none: &["boostChannelId", "boostImageUrl"],
        card_design: Some("boostCardDesign"),
    }
);

welcome_form!(
    /// The roles given on arrival, for the tag of the server and for a status.
    AutoRolesSettings,
    "auto_roles",
    Fields {
        toggles: &["tagAutoRoleEnabled", "statusScanEnabled"],
        texts: &["statusScanKeyword", "statusScanScope"],
        may_be_none: &["joinRoleId", "tagAutoRoleId", "statusScanRoleId"],
        card_design: None,
    }
);

impl AutoRolesSettings {
    /// The role of the tag, as the protection of the server reads its own.
    pub fn for_protection(&self) -> Map<String, Value> {
        let mut sent = self.body();
        let mut taken = |name: &str| sent.remove(name).unwrap_or_default();
        Map::from_iter([
            ("tagRoleEnabled".to_string(), taken("tagAutoRoleEnabled")),
            ("tagRoleId".to_string(), taken("tagAutoRoleId")),
        ])
    }
}
