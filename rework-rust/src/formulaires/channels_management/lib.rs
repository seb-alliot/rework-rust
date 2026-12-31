//! The channels of a server: `/dashboard/{guild_id}/channels-management` and
//! `/channel-health`. The two that rename one are written by hand: only Discord
//! keeps its name.
mod health;
pub mod one_channel;
mod sent_settings;
mod threads;
mod voice;

pub use health::{
    applied_preset::{AppliedPreset, BALANCED, Limits, PRESETS},
    channel_health_settings::ChannelHealthSettings,
    judged_channel::JudgedChannel,
    resolved_alert::ResolvedAlert,
};
pub use one_channel::{
    channel_feature::ChannelFeature,
    pinned_message::{PINNED_LIMITS, PinnedLimits, PinnedMessage},
    renamed_channel::RenamedChannel,
    trap_channel::{DURATIONS, GRACES, MONTH, SANCTIONS, TrapChannel},
};
pub use sent_settings::SentSettings;
pub use threads::{
    naming_rule::{LONGEST_RULE, NAMED_BY, NamingRule, WITH_VALUE},
    panel_button::{BUTTON_LIMITS, ButtonLimits, PanelButton, SLOW_MODES},
    panel_question::PanelQuestion,
};
pub use voice::{
    access_to_temp_channels::{AccessToTempChannels, MOST_ROLES, OVERFLOWS, RESPONDERS},
    own_counter::{COUNTED, OwnCounter},
    renamed_open_channel::RenamedOpenChannel,
    reserved_open_channel::ReservedOpenChannel,
    voice_generator::{MOST_ALLOWED_ROLES, MOST_USERS, VoiceGenerator},
};

use runique::prelude::RuniqueForm;

use base_writing::format::is_discord_id;
use form_shared::{once_each, refuse};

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

/// The Discord ids picked in the field `name`, each once: the first `most`.
fn picked_ids(form: &impl RuniqueForm, name: &str, most: usize) -> Vec<String> {
    let ids = form.cleaned_enums::<String>(name);
    let mut ids = once_each(ids.into_iter().filter(|id| is_discord_id(id)));
    ids.truncate(most);
    ids
}
