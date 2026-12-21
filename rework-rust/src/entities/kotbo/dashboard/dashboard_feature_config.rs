use runique::prelude::*;

model! {
    DashboardFeatureConfig,
    table: "dashboard_feature_configs",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // ex: "daily_algo", "youtube", "digest", "sanctions", etc.
        feature_key: text [required],
        // Nom lisible
        feature_name: text [required],

        enabled: bool [default: true],

        // Configuration Discord
        // Salon principal pour la feature
        channel_id: text [nullable],
        // Salon secondaire si nécessaire
        secondary_channel_id: text [nullable],
        // Rôle requis pour accéder
        required_role_id: text [nullable],
        // Rôle à mentionner pour les notifications
        notification_role_id: text [nullable],

        // Configuration notifications
        // Notifier sur Discord
        notify_via_discord_channel: bool [default: true],
        // Notifier en MP
        notify_via_dm: bool [default: false, column: "notifyViaDM"],
        // Notifier seulement les rôles staff spécifiés
        notify_only_staff_roles: bool [default: false],

        // Logging et suivi
        logging_enabled: bool [default: true],
        // Suivre les activités des utilisateurs
        user_activity_tracking: bool [default: true],

        // Configuration supplémentaire (JSON pour flexibilité)
        // Pour stocker des config spécifiques à chaque feature
        metadata: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_feature_configs_guildId_fkey",
        has_many: DashboardFeatureRoleAccess via feature_id as role_access_by_role,
        has_many: DashboardRoleAccess via feature_id as role_access,
        has_many: NotificationTarget via feature_id as notification_targets,
    },
    meta: {
        unique_together: [
            (guild_id, feature_key) as "dashboard_feature_configs_guildId_featureKey_key",
        ],
        indexes: [
            (guild_id, enabled) as "dashboard_feature_configs_guildId_enabled_idx",
        ],
    },
}
