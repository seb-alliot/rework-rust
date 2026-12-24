//! `POST …/channels-management/temp-voice/generators/{row}`: a voice channel that makes
//! temporary ones, besides the main one. By hand: the bot keeps the list whole, and
//! makes the channel and the category of those that have none.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::channels_management::refuse_unknown_channel;
use base::common::writing::format::is_discord_id;
use form_shared::once_each;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct VoiceGenerator {
    pub form: Forms,
}

/// What Discord lets in a voice channel.
pub const MOST_USERS: i64 = 99;
pub const MOST_ALLOWED_ROLES: usize = 10;

const TEMPLATE: &str = "nameTemplate";
const REQUIRED_ROLE: &str = "requiredRoleId";
const LIMIT: &str = "userLimit";
const LOCKED: &str = "lockOnCreate";
const CHAT: &str = "textChat";
const CHATS: [&str; 5] = ["inherit", "open", "inVoice", "locked", "nobody"];
const ALLOWED_ROLES: &str = "autoAllowRoleIds";
const POWERS: &str = "ownerPowers";
const KNOWN_POWERS: [&str; 5] = ["mute", "deafen", "move", "manageChannel", "manageMessages"];
/// Each with the button that has the bot make it.
const PLACES: [(&str, &str); 2] = [
    ("channelId", "makesChannel"),
    ("categoryId", "makesCategory"),
];
/// How its panel looks. Left empty, it is as the server's.
const LOOKS: [(&str, &[&str]); 5] = [
    ("panelMode", &["CLASSIC", "FLAT"]),
    ("panelComponents", &["V2", "V1"]),
    ("stateLayout", &["GRID3", "GRID2", "TABLE", "CARDS"]),
    ("stateColors", &["NEUTRAL", "DARK", "LIGHT"]),
    (
        "reservationFallbackMode",
        &["ANY_ROLE", "MEMBERS", "FORBIDDEN"],
    ),
];

impl VoiceGenerator {
    pub const NAME: &'static str = "voice_generator";

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    /// The generator, as the bot keeps it.
    pub fn body(&self) -> Value {
        let roles = self.cleaned_enums::<String>(ALLOWED_ROLES);
        let mut roles = once_each(roles.into_iter().filter(|id| is_discord_id(id)));
        roles.truncate(MOST_ALLOWED_ROLES);
        let mut powers = self.cleaned_enums::<String>(POWERS);
        powers.retain(|power| KNOWN_POWERS.contains(&power.as_str()));
        let mut body = json!({
            TEMPLATE: self.cleaned::<String>(TEMPLATE).unwrap_or_default(),
            REQUIRED_ROLE: self.cleaned::<String>(REQUIRED_ROLE),
            LIMIT: self.cleaned::<i64>(LIMIT).unwrap_or_default(),
            LOCKED: self.is_on(LOCKED),
            CHAT: self.cleaned::<String>(CHAT).unwrap_or_default(),
            ALLOWED_ROLES: roles,
            POWERS: powers,
        });
        for (name, makes_it) in PLACES {
            let place = self
                .cleaned::<String>(name)
                .filter(|_| !self.is_on(makes_it));
            body[name] = place.into();
        }
        for (name, _) in LOOKS {
            body[name] = self.cleaned::<String>(name).into();
        }
        body
    }
}

impl FormAccess for VoiceGenerator {
    impl_form_access!();

    // Drawn by the page, once for each generator.
    fn register_fields(form: &mut Forms) {
        for (name, makes_it) in PLACES {
            form.field(&HiddenField::new(name));
            form.field(&BooleanField::new(makes_it).checked_value("on"));
        }
        form.field(&TextField::plaintext(TEMPLATE));
        for name in [REQUIRED_ROLE, ALLOWED_ROLES, POWERS] {
            form.field(&HiddenField::new(name));
        }
        let limit = NumericField::integer(LIMIT)
            .min_i64(0, "")
            .max_i64(MOST_USERS, "");
        form.field(&limit);
        form.field(&BooleanField::new(LOCKED).checked_value("on"));
        let mut chats = ChoiceField::new(CHAT).required();
        for value in CHATS {
            chats = chats.add_choice(value, "");
        }
        form.field(&chats);
        for (name, values) in LOOKS {
            let mut look = ChoiceField::new(name);
            for value in values {
                look = look.add_choice(value, "");
            }
            form.field(&look);
        }
    }
}

#[async_trait]
impl RuniqueForm for VoiceGenerator {
    async fn clean_field(&mut self, name: &str) -> bool {
        let Some((_, makes_it)) = PLACES.into_iter().find(|(place, _)| *place == name) else {
            return true;
        };
        self.is_on(makes_it) || refuse_unknown_channel(self, name)
    }
}
