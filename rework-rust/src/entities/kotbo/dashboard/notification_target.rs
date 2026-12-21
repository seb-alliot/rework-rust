use runique::prelude::*;

model! {
    NotificationTarget,
    table: "notification_targets",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        NotificationTargetType as "NotificationTargetType": [
            DiscordChannel = "DISCORD_CHANNEL",
            DiscordRole = "DISCORD_ROLE",
            DmStaffRole = "DM_STAFF_ROLE",
            Email = "EMAIL",
        ],
    },
    {
        guild_id: text [required],
        feature_id: Pk [required, column: "featureConfigId"],

        // DISCORD_CHANNEL, DISCORD_ROLE, DM_STAFF_ROLE, EMAIL
        target_type: choice [enum(NotificationTargetType), required],
        // ID du rôle, channel, ou autre selon le type
        target_id: text [nullable],

        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: DashboardFeatureConfig via feature_id [cascade, cascade] as "notification_targets_featureConfigId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, feature_id) as "notification_targets_guildId_featureConfigId_idx",
        ],
    },
}
