use runique::prelude::*;

model! {
    DashboardRoleAccess,
    table: "dashboard_role_accesses",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        feature_id: Pk [required, column: "featureConfigId"],
        // Niveau du rôle staff (0 = Helper, 1 = Mod, 2 = Admin, etc.)
        staff_role_level: int [required],

        can_view: bool [default: false],
        can_moderate: bool [default: false],
        can_configure: bool [default: false],
        can_delete: bool [default: false],
        metadata: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: DashboardFeatureConfig via feature_id [cascade, cascade] as "dashboard_role_accesses_featureConfigId_fkey",
    },
    meta: {
        unique_together: [
            (feature_id, staff_role_level) as "dashboard_role_accesses_featureConfigId_staffRoleLevel_key",
        ],
        indexes: [
            (guild_id, feature_id) as "dashboard_role_accesses_guildId_featureConfigId_idx",
        ],
    },
}
