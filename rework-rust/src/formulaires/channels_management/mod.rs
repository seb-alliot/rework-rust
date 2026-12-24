//! The channels of a server: `/dashboard/{guild_id}/channels-management` and
//! `/channel-health`. The two that rename one are written by hand: only Discord
//! keeps its name.
mod access_to_temp_channels;
mod applied_preset;
mod channel_feature;
mod channel_health_settings;
mod judged_channel;
mod naming_rule;
mod new_thread_panel;
mod own_counter;
mod panel_button;
mod panel_question;
mod pinned_message;
mod renamed_channel;
mod renamed_open_channel;
mod reserved_open_channel;
mod resolved_alert;
mod sent_settings;
mod trap_channel;
mod voice_generator;

pub use access_to_temp_channels::{AccessToTempChannels, MOST_ROLES, OVERFLOWS, RESPONDERS};
pub use applied_preset::{AppliedPreset, BALANCED, Limits, PRESETS};
pub use channel_feature::ChannelFeature;
pub use channel_health_settings::ChannelHealthSettings;
pub use judged_channel::JudgedChannel;
pub use naming_rule::{LONGEST_RULE, NAMED_BY, NamingRule, WITH_VALUE};
pub use new_thread_panel::NewThreadPanel;
pub use own_counter::{COUNTED, OwnCounter};
pub use panel_button::{BUTTON_LIMITS, ButtonLimits, PanelButton, SLOW_MODES};
pub use panel_question::PanelQuestion;
pub use pinned_message::{PINNED_LIMITS, PinnedLimits, PinnedMessage};
pub use renamed_channel::RenamedChannel;
pub use renamed_open_channel::RenamedOpenChannel;
pub use reserved_open_channel::ReservedOpenChannel;
pub use resolved_alert::ResolvedAlert;
pub use sent_settings::SentSettings;
pub use trap_channel::{DURATIONS, GRACES, MONTH, SANCTIONS, TrapChannel};
pub use voice_generator::{MOST_ALLOWED_ROLES, MOST_USERS, VoiceGenerator};

use runique::prelude::RuniqueForm;

use crate::{common::format::is_discord_id, formulaires::shared::refuse};

/// What Discord allows.
const LONGEST_NAME: usize = 100;

/// A `clean_field`: the field `name` holds a channel, or nothing.
fn refuse_unknown_channel(form: &mut impl RuniqueForm, name: &str) -> bool {
    match form.cleaned::<String>(name) {
        Some(id) if !is_discord_id(&id) => refuse(
            form.forms_mut(),
            name,
            "dashboard.api_err_tv_channel_not_found",
        ),
        _ => true,
    }
}
