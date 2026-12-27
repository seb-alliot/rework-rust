//! `POST …/channels-management/honeypot`: the channel whose only visitors are
//! robots. By hand: the bot makes the channel, and writes its message again.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::refuse_unknown_channel;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct TrapChannel {
    pub form: Forms,
}

pub const SANCTIONS: [(&str, &str); 6] = [
    ("TIMEOUT", "cm_opt_timeout_default"),
    ("BAN", "cm_opt_ban_perm"),
    ("SOFTBAN", "cm_opt_softban"),
    ("KICK", "cm_opt_kick_simple"),
    ("WARN", "cm_opt_warn_simple"),
    ("JAIL", "cm_opt_jail"),
];
/// Those that end by themselves.
const WITH_DURATION: [&str; 3] = ["TIMEOUT", "BAN", "JAIL"];
/// In minutes. Discord mutes a member for 28 days at most.
pub const DURATIONS: [(i64, &str); 3] = [
    (60, "arx_duration_1h"),
    (1440, "arx_duration_1d"),
    (10_080, "arx_duration_7d"),
];
pub const MONTH: (i64, &str) = (43_200, "arx_duration_30d");
/// In seconds.
pub const GRACES: [(i64, &str); 5] = [
    (0, "cmx_hp_immediate"),
    (30, "cmx_hp_ask_30s"),
    (60, "cmx_hp_ask_1m"),
    (120, "cmx_hp_ask_2m"),
    (300, "cmx_hp_ask_5m"),
];

const CHANNEL: &str = "honeypotChannelId";
const SANCTION: &str = "honeypotSanction";
const DURATION: &str = "honeypotDurationMin";
const GRACE: &str = "honeypotGraceSeconds";
/// The button that has the bot make the channel.
const MAKES_CHANNEL: &str = "createHoneypotChannel";
/// What the bot writes in the channel, and its longest: without it, its own words.
const NOTICE: [(&str, u32); 2] = [("honeypotNoticeTitle", 256), ("honeypotNoticeDesc", 2000)];
const SWITCHES: [&str; 3] = ["honeypotEnabled", "honeypotReinvite", "honeypotShowCount"];

impl TrapChannel {
    pub const NAME: &'static str = "trap_channel";

    pub fn makes_channel(&self) -> bool {
        self.cleaned(MAKES_CHANNEL).unwrap_or_default()
    }

    fn number(&self, name: &str) -> Option<i64> {
        self.cleaned::<String>(name)?.parse().ok()
    }

    /// What the bot is sent.
    pub fn body(&self) -> Value {
        let sanction = self.cleaned::<String>(SANCTION).unwrap_or_default();
        let mut body = json!({
            CHANNEL: self.cleaned::<String>(CHANNEL),
            SANCTION: sanction,
            GRACE: self.number(GRACE).unwrap_or_default(),
        });
        for name in SWITCHES {
            body[name] = self.cleaned::<bool>(name).unwrap_or_default().into();
        }
        for (name, _) in NOTICE {
            let written = self.cleaned::<String>(name);
            body[name] = written.map(|text| text.replace("\r\n", "\n")).into();
        }
        // The one of the others stays as it was.
        if WITH_DURATION.contains(&sanction.as_str()) {
            body[DURATION] = self.number(DURATION).into();
        }
        if self.makes_channel() {
            body["honeypotEnabled"] = true.into();
            body[CHANNEL] = Value::Null;
            body[MAKES_CHANNEL] = true.into();
        }
        body
    }
}

impl FormAccess for TrapChannel {
    impl_form_access!();

    // Drawn by the page, which shows the fields the sanction asks for.
    fn register_fields(form: &mut Forms) {
        for name in SWITCHES.into_iter().chain([MAKES_CHANNEL]) {
            form.field(&BooleanField::new(name).checked_value("on"));
        }
        form.field(&HiddenField::new(CHANNEL));
        for (name, longest) in NOTICE {
            form.field(&TextField::plaintext(name).max_length(longest, ""));
        }
        let mut sanctions = ChoiceField::new(SANCTION).required();
        for (value, _) in SANCTIONS {
            sanctions = sanctions.add_choice(value, "");
        }
        form.field(&sanctions);
        let mut durations = ChoiceField::new(DURATION);
        for (minutes, _) in DURATIONS.into_iter().chain([MONTH]) {
            durations = durations.add_choice(&minutes.to_string(), "");
        }
        form.field(&durations);
        let mut graces = ChoiceField::new(GRACE).required();
        for (seconds, _) in GRACES {
            graces = graces.add_choice(&seconds.to_string(), "");
        }
        form.field(&graces);
    }
}

#[async_trait]
impl RuniqueForm for TrapChannel {
    async fn clean_field(&mut self, name: &str) -> bool {
        name != CHANNEL || self.makes_channel() || refuse_unknown_channel(self, CHANNEL)
    }
}
