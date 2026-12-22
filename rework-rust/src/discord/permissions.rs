//! Discord's permissions, one bit each.

pub const ADMINISTRATOR: u128 = 1 << 3;
pub const MANAGE_GUILD: u128 = 1 << 5;
pub const VIEW_CHANNEL: u128 = 1 << 10;
pub const MANAGE_MESSAGES: u128 = 1 << 13;
pub const MANAGE_WEBHOOKS: u128 = 1 << 29;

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
