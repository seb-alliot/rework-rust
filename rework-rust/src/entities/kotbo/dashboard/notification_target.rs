use runique::prelude::*;

model! {
    NotificationTarget,
    table: "notification_targets",
    pk: id => Pk,
    enums: {
        NotificationTargetType: [
            DiscordChannel = "DISCORD_CHANNEL",
            DiscordRole = "DISCORD_ROLE",
            DmStaffRole = "DM_STAFF_ROLE",
            Email = "EMAIL",
        ],
    },
    {
        guild_id: text [required],
        feature_id: Pk [required],

        // DISCORD_CHANNEL, DISCORD_ROLE, DM_STAFF_ROLE, EMAIL
        target_type: choice [enum(NotificationTargetType), required],
        // ID du rôle, channel, ou autre selon le type
        target_id: text [nullable],

        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: DashboardFeatureConfig via feature_id [cascade],
    },
    meta: {
        indexes: [(guild_id, feature_id)],
    },
}
