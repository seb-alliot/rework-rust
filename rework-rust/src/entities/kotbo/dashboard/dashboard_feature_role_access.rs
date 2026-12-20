use runique::prelude::*;

model! {
    DashboardFeatureRoleAccess,
    table: "dashboard_feature_roles",
    pk: id => Pk,
    {
        guild_id: text [required],
        feature_id: Pk [required],
        role_id: text [required],

        can_view: bool [default: false],
        can_moderate: bool [default: false],
        can_configure: bool [default: false],
        can_delete: bool [default: false],
        metadata: json [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: DashboardFeatureConfig via feature_id [cascade],
    },
    meta: {
        unique_together: [(feature_id, role_id)],
        indexes: [(guild_id, feature_id)],
    },
}
