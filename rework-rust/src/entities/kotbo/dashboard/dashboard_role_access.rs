use runique::prelude::*;

model! {
    DashboardRoleAccess,
    table: "dashboard_role_accesses",
    pk: id => Pk,
    {
        guild_id: text [required],
        feature_id: Pk [required],
        // Niveau du rôle staff (0 = Helper, 1 = Mod, 2 = Admin, etc.)
        staff_role_level: int [required],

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
        unique_together: [(feature_id, staff_role_level)],
        indexes: [(guild_id, feature_id)],
    },
}
