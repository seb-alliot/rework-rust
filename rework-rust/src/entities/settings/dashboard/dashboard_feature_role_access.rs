use runique::prelude::*;

model! {
    DashboardFeatureRoleAccess,
    table: "dashboard_feature_role_accesses",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        feature_id: Pk [required, column: "featureConfigId"],
        role_id: text [required],

        can_view: bool [default: false],
        can_moderate: bool [default: false],
        can_configure: bool [default: false],
        can_delete: bool [default: false],
        metadata: json_binary [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: DashboardFeatureConfig via feature_id [cascade, cascade] as "dashboard_feature_role_accesses_featureConfigId_fkey",
    },
    meta: {
        unique_together: [
            (feature_id, role_id) as "dashboard_feature_role_accesses_featureConfigId_roleId_key",
        ],
        indexes: [
            (guild_id, feature_id) as "dashboard_feature_role_accesses_guildId_featureConfigId_idx",
        ],
    },
}
