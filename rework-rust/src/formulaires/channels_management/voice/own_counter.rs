//! `POST …/channels-management/stats/own/{row}`: a counter of the server's own, one of
//! a list. By hand: the bot keeps the list whole, and makes the channel of those that
//! have none.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::channels_management::refuse_unknown_channel;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct OwnCounter {
    pub form: Forms,
}

/// What it counts.
pub const COUNTED: [(&str, &str); 10] = [
    ("members", "cm_opt_members_total"),
    ("bots", "cm_opt_bots_total"),
    ("online", "cm_opt_members_online"),
    ("voice", "cm_opt_members_voice"),
    ("role", "cm_opt_specific_role"),
    ("channels", "cm_opt_channels_total"),
    ("categories", "cm_opt_categories_total"),
    ("activity", "cm_opt_activity_24h"),
    ("boosts", "cm_opt_server_boosts"),
    ("goal", "cm_opt_member_goal"),
];

const ENABLED: &str = "enabled";
const KIND: &str = "type";
const CHANNEL: &str = "channelId";
/// Set by a command of the bot, not by the page.
const CHANNEL_KIND: &str = "channelType";
const TEMPLATE: &str = "template";
const ROLE: &str = "roleTargetId";
const GOAL: &str = "goalTarget";
/// The button that has the bot make the channel.
const MAKES_CHANNEL: &str = "makesChannel";

impl OwnCounter {
    pub const NAME: &'static str = "own_counter";

    fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }

    fn is_on(&self, name: &str) -> bool {
        self.cleaned(name).unwrap_or_default()
    }

    /// The counter, as the bot keeps it.
    pub fn body(&self) -> Value {
        let channel = if self.is_on(MAKES_CHANNEL) {
            String::new()
        } else {
            self.text(CHANNEL)
        };
        let mut body = json!({
            ENABLED: self.is_on(ENABLED),
            KIND: self.text(KIND),
            CHANNEL: channel,
            TEMPLATE: self.text(TEMPLATE),
            ROLE: self.text(ROLE),
            GOAL: self.cleaned::<i64>(GOAL),
        });
        if let Some(kind) = self.cleaned::<String>(CHANNEL_KIND) {
            body[CHANNEL_KIND] = kind.into();
        }
        body
    }
}

impl FormAccess for OwnCounter {
    impl_form_access!();

    // Drawn by the page, once for each counter.
    fn register_fields(form: &mut Forms) {
        for name in [ENABLED, MAKES_CHANNEL] {
            form.field(&BooleanField::new(name).checked_value("on"));
        }
        let mut kinds = ChoiceField::new(KIND).required();
        for (value, _) in COUNTED {
            kinds = kinds.add_choice(value, "");
        }
        form.field(&kinds);
        for name in [CHANNEL, CHANNEL_KIND, ROLE] {
            form.field(&HiddenField::new(name));
        }
        form.field(&TextField::plaintext(TEMPLATE));
        form.field(&NumericField::integer(GOAL));
    }
}

#[async_trait]
impl RuniqueForm for OwnCounter {
    async fn clean_field(&mut self, name: &str) -> bool {
        name != CHANNEL || self.is_on(MAKES_CHANNEL) || refuse_unknown_channel(self, CHANNEL)
    }
}
