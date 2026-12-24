//! `POST …/channels-management/access-requests`: who is let in a temporary channel
//! that is locked, and what the staff may do in those of others. By hand: the bot
//! keeps them, in the settings of the temporary channels.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::channels_management::refuse_unknown_channel;
use base::common::writing::format::is_discord_id;
use form_shared::once_each;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AccessToTempChannels {
    pub form: Forms,
}

pub const RESPONDERS: [(&str, &str); 2] = [
    ("OWNER", "cm_ar_responders_owner"),
    ("OWNER_AND_STAFF", "cm_ar_responders_owner_staff"),
];
const NOTIFIED: [&str; 3] = ["VOICE", "DM", "CHANNEL"];
pub const OVERFLOWS: [(&str, &str); 4] = [
    ("ASK", "cm_ar_reservation_overflow_ask"),
    ("NOTHING", "cm_ar_reservation_overflow_nothing"),
    ("MOVE", "cm_ar_reservation_overflow_move"),
    ("DISCONNECT", "cm_ar_reservation_overflow_disconnect"),
];
const FALLBACKS: [&str; 3] = ["ANY_ROLE", "MEMBERS", "FORBIDDEN"];
/// The most roles a menu of Discord offers.
pub const MOST_ROLES: usize = 25;

const ENABLED: &str = "enabled";
const NOTIFIED_CHANNEL: &str = "notifyChannelId";
/// In minutes.
const DELAYS: [&str; 2] = ["requestExpiresMinutes", "denyCooldownMinutes"];
const LONGEST_DELAY: i64 = 1440;
/// Given to the staff, or kept for the administrators.
const PERMISSIONS: [&str; 7] = [
    "canRename",
    "canChangeLimit",
    "canLock",
    "canChangeWriteMode",
    "canKickOrBan",
    "canReserve",
    "canTransfer",
];
const COMPACT: &str = "panelCompactMode";
const ROLES: &str = "reservableRoleIds";
const FALLBACK_CHANNEL: &str = "reservationFallbackChannelId";

/// The lists of the form, and what each may hold.
fn lists() -> [(&'static str, Vec<&'static str>); 4] {
    let values = |options: &[(&'static str, &str)]| options.iter().map(|(each, _)| *each).collect();
    [
        ("responders", values(&RESPONDERS)),
        ("notifyVia", NOTIFIED.to_vec()),
        ("reservationOverflow", values(&OVERFLOWS)),
        ("reservationFallbackMode", FALLBACKS.to_vec()),
    ]
}

impl AccessToTempChannels {
    pub const NAME: &'static str = "access_to_temp_channels";

    fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        let mut request = json!({
            ENABLED: self.cleaned::<bool>(ENABLED).unwrap_or_default(),
            "responders": self.text("responders"),
            "notifyVia": self.text("notifyVia"),
            NOTIFIED_CHANNEL: self.cleaned::<String>(NOTIFIED_CHANNEL),
        });
        for name in DELAYS {
            request[name] = self.cleaned::<i64>(name).into();
        }
        let roles = self.cleaned_enums::<String>(ROLES);
        let mut roles = once_each(roles.into_iter().filter(|id| is_discord_id(id)));
        roles.truncate(MOST_ROLES);
        let mut staff = json!({
            COMPACT: self.cleaned::<bool>(COMPACT).unwrap_or_default(),
            ROLES: roles,
            "reservationOverflow": self.text("reservationOverflow"),
            FALLBACK_CHANNEL: self.cleaned::<String>(FALLBACK_CHANNEL),
            "reservationFallbackMode": self.text("reservationFallbackMode"),
        });
        for name in PERMISSIONS {
            staff[name] = (self.text(name) == "true").into();
        }
        json!({
            "tempVoiceAccessRequest": request,
            "tempVoiceModPermissions": staff,
        })
    }
}

impl FormAccess for AccessToTempChannels {
    impl_form_access!();

    // Drawn by the page, which shows the fields the others ask for.
    fn register_fields(form: &mut Forms) {
        for name in [ENABLED, COMPACT] {
            form.field(&BooleanField::new(name).checked_value("on"));
        }
        for name in [NOTIFIED_CHANNEL, FALLBACK_CHANNEL, ROLES] {
            form.field(&HiddenField::new(name));
        }
        for name in DELAYS {
            let delay = NumericField::integer(name)
                .min_i64(1, "")
                .max_i64(LONGEST_DELAY, "");
            form.field(&delay.required());
        }
        for (name, values) in lists() {
            let mut list = ChoiceField::new(name).required();
            for value in values {
                list = list.add_choice(value, "");
            }
            form.field(&list);
        }
        for name in PERMISSIONS {
            let list = ChoiceField::new(name).required();
            form.field(&list.add_choice("true", "").add_choice("false", ""));
        }
    }
}

#[async_trait]
impl RuniqueForm for AccessToTempChannels {
    async fn clean_field(&mut self, name: &str) -> bool {
        ![NOTIFIED_CHANNEL, FALLBACK_CHANNEL].contains(&name) || refuse_unknown_channel(self, name)
    }
}
