//! Discord's permissions, one bit each.
use runique::prelude::{Deserialize, Deserializer};

pub const CREATE_INVITES: u128 = 1;
pub const KICK_MEMBERS: u128 = 1 << 1;
pub const BAN_MEMBERS: u128 = 1 << 2;
pub const ADMINISTRATOR: u128 = 1 << 3;
pub const MANAGE_CHANNELS: u128 = 1 << 4;
pub const MANAGE_GUILD: u128 = 1 << 5;
pub const ADD_REACTIONS: u128 = 1 << 6;
pub const VIEW_AUDIT_LOG: u128 = 1 << 7;
pub const VIEW_CHANNEL: u128 = 1 << 10;
pub const SEND_MESSAGES: u128 = 1 << 11;
pub const MANAGE_MESSAGES: u128 = 1 << 13;
pub const EMBED_LINKS: u128 = 1 << 14;
pub const ATTACH_FILES: u128 = 1 << 15;
pub const READ_MESSAGE_HISTORY: u128 = 1 << 16;
pub const MENTION_EVERYONE: u128 = 1 << 17;
pub const USE_EXTERNAL_EMOJIS: u128 = 1 << 18;
pub const CONNECT: u128 = 1 << 20;
pub const SPEAK: u128 = 1 << 21;
pub const MUTE_MEMBERS: u128 = 1 << 22;
pub const DEAFEN_MEMBERS: u128 = 1 << 23;
pub const MOVE_MEMBERS: u128 = 1 << 24;
pub const MANAGE_NICKNAMES: u128 = 1 << 27;
pub const MANAGE_ROLES: u128 = 1 << 28;
pub const MANAGE_WEBHOOKS: u128 = 1 << 29;
pub const MANAGE_EXPRESSIONS: u128 = 1 << 30;
pub const USE_APPLICATION_COMMANDS: u128 = 1 << 31;
pub const MANAGE_EVENTS: u128 = 1 << 33;
pub const MANAGE_THREADS: u128 = 1 << 34;
pub const CREATE_PUBLIC_THREADS: u128 = 1 << 35;
pub const CREATE_PRIVATE_THREADS: u128 = 1 << 36;
pub const USE_EXTERNAL_STICKERS: u128 = 1 << 37;
pub const SEND_MESSAGES_IN_THREADS: u128 = 1 << 38;
pub const MODERATE_MEMBERS: u128 = 1 << 40;
pub const CREATE_EVENTS: u128 = 1 << 44;
pub const SEND_VOICE_MESSAGES: u128 = 1 << 46;

/// The permissions by bit, under the names the dashboard knows.
const NAMES: [(u32, &str); 53] = [
    (0, "CreateInstantInvite"),
    (1, "KickMembers"),
    (2, "BanMembers"),
    (3, "Administrator"),
    (4, "ManageChannels"),
    (5, "ManageGuild"),
    (6, "AddReactions"),
    (7, "ViewAuditLog"),
    (8, "PrioritySpeaker"),
    (9, "Stream"),
    (10, "ViewChannel"),
    (11, "SendMessages"),
    (12, "SendTTSMessages"),
    (13, "ManageMessages"),
    (14, "EmbedLinks"),
    (15, "AttachFiles"),
    (16, "ReadMessageHistory"),
    (17, "MentionEveryone"),
    (18, "UseExternalEmojis"),
    (19, "ViewGuildInsights"),
    (20, "Connect"),
    (21, "Speak"),
    (22, "MuteMembers"),
    (23, "DeafenMembers"),
    (24, "MoveMembers"),
    (25, "UseVAD"),
    (26, "ChangeNickname"),
    (27, "ManageNicknames"),
    (28, "ManageRoles"),
    (29, "ManageWebhooks"),
    (30, "ManageEmojisAndStickers"),
    (30, "ManageGuildExpressions"),
    (31, "UseApplicationCommands"),
    (32, "RequestToSpeak"),
    (33, "ManageEvents"),
    (34, "ManageThreads"),
    (35, "CreatePublicThreads"),
    (36, "CreatePrivateThreads"),
    (37, "UseExternalStickers"),
    (38, "SendMessagesInThreads"),
    (39, "UseEmbeddedActivities"),
    (40, "ModerateMembers"),
    (41, "ViewCreatorMonetizationAnalytics"),
    (42, "UseSoundboard"),
    (43, "CreateGuildExpressions"),
    (44, "CreateEvents"),
    (45, "UseExternalSounds"),
    (46, "SendVoiceMessages"),
    (48, "SetVoiceChannelStatus"),
    (49, "SendPolls"),
    (50, "UseExternalApps"),
    (51, "PinMessages"),
    (52, "BypassSlowmode"),
];

/// Discord writes permissions as a number in a text, and adds some over time:
/// 128 bits leave room for them.
pub fn parse(permissions: &str) -> u128 {
    permissions.parse().unwrap_or(0)
}

/// The same in a field of what Discord answers: read once, not at each question.
pub fn written<'de, D: Deserializer<'de>>(field: D) -> Result<u128, D::Error> {
    String::deserialize(field).map(|permissions| parse(&permissions))
}

/// Whether they include `needed`. An administrator has every permission.
pub fn include(permissions: u128, needed: u128) -> bool {
    permissions & (ADMINISTRATOR | needed) != 0
}

/// Whether they let their holder manage the server.
pub fn manage_server(permissions: u128) -> bool {
    permissions & (ADMINISTRATOR | MANAGE_GUILD) != 0
}

pub fn names(permissions: u128) -> Vec<&'static str> {
    NAMES
        .iter()
        .filter(|(bit, _)| permissions & (1 << bit) != 0)
        .map(|(_, name)| *name)
        .collect()
}
