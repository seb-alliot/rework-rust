//! `POST /dashboard/{guild_id}/logs/settings/capture`: which changes are kept, for how
//! long, and what is left out. `guild::discord_logs::changes::kept_changes` keeps the
//! limits and the refusals.
use runique::prelude::*;

use entities_measures::audit_logger_config;
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Lines, NumberIfAny, Several, Toggle},
    describe,
};

#[form(
    schema = audit_logger_config,
    fields = [
        enabled, retention_days, capture_messages, capture_members, capture_roles,
        capture_channels
    ]
)]
pub struct ChangeRecording;

impl PageForm for ChangeRecording {
    const NAME: &'static str = "change_recording";
    const FIELDS: &'static [Field] = &[
        ("enabled", Toggle),
        ("captureMessages", Toggle),
        ("captureMembers", Toggle),
        ("captureRoles", Toggle),
        ("captureChannels", Toggle),
        // Left empty, it stays as it is.
        ("retentionDays", NumberIfAny),
        ("ignoredChannelIds", Several),
        ("ignoredUserIds", Lines),
    ];
}

impl RuniqueForm for ChangeRecording {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}
