//! `POST /dashboard/{guild_id}/announcement/{tab}/save`: what is said to who arrives,
//! leaves or boosts, and the roles given alone. The bot writes them
//! (`PATCH /announcement`): it keeps the automatic roles in memory.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::as_written;
use form_shared::settings_parts::{id_sent, toggle, toggles_sent};

/// The fields of a form, by how each is sent.
struct Fields {
    toggles: &'static [&'static str],
    texts: &'static [&'static str],
    /// `null` when empty.
    may_be_none: &'static [&'static str],
}

impl Fields {
    fn register(&self, form: &mut Forms) {
        for name in self.toggles {
            toggle(form, name);
        }
        for name in self.texts.iter().chain(self.may_be_none) {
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
        sent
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
    }
);

welcome_form!(
    DepartureMessage,
    "departure_message",
    Fields {
        toggles: &["leaveEnabled"],
        texts: &["leaveMessage"],
        may_be_none: &["leaveChannelId"],
    }
);

welcome_form!(
    BoostMessage,
    "boost_message",
    Fields {
        toggles: &["boostEnabled", "boostImageEnabled"],
        texts: &["boostMessage"],
        may_be_none: &["boostChannelId", "boostImageUrl"],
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
