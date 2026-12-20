use runique::prelude::*;

// Droit accordé à une personne précise (hors rôle) : un tutorat validé débloque
// des modules sans passer par un rôle Discord. S'ajoute aux droits par rôle.
model! {
    DashboardFeatureUserAccess,
    table: "dashboard_feature_user_accesses",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        feature_key: text [required],

        can_view: bool [default: true],
        can_moderate: bool [default: true],

        source: text [default: "TUTORING"],
        source_id: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, feature_key) as "dashboard_feature_user_accesses_key"],
        indexes: [(guild_id, source_id)],
    },
}
