//! What a task may do, and whether it needs a channel for it.
pub const RESET: &str = "CHANNEL_RESET";
pub const MESSAGE: &str = "SEND_MESSAGE";
const BACKUP: &str = "SERVER_BACKUP";
pub const GIVEAWAY: &str = "LAUNCH_GIVEAWAY";
pub const LOCK: &str = "CHANNEL_LOCK";
pub const UNLOCK: &str = "CHANNEL_UNLOCK";
pub const XP_BOOST: &str = "LAUNCH_XP_BOOST";

/// What a task does: its name in the list, then in the form.
pub const KINDS: [(&str, &str, &str); 8] = [
    (
        RESET,
        "schedules_type_channel_reset",
        "schedules_form_type_reset_option",
    ),
    (
        BACKUP,
        "schedules_type_server_backup",
        "schedules_form_type_backup_option",
    ),
    (
        "DATA_EXPORT",
        "schedules_type_data_export",
        "schedules_form_type_export_option",
    ),
    (MESSAGE, "schx_type_message", "schx_type_message"),
    (
        GIVEAWAY,
        "schedules_type_launch_giveaway",
        "schedules_type_launch_giveaway",
    ),
    (
        LOCK,
        "schedules_type_channel_lock",
        "schedules_type_channel_lock",
    ),
    (
        UNLOCK,
        "schedules_type_channel_unlock",
        "schedules_type_channel_unlock",
    ),
    (
        XP_BOOST,
        "schedules_type_xp_boost",
        "schedules_type_xp_boost",
    ),
];

/// What a kind of task does with a channel.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChannelUse {
    Required,
    /// A giveaway goes to the channel of its template, a boost isn't announced.
    Optional,
    Unused,
}

impl ChannelUse {
    pub fn of(kind: &str) -> Self {
        match kind {
            BACKUP => Self::Unused,
            GIVEAWAY | XP_BOOST => Self::Optional,
            _ => Self::Required,
        }
    }
}
