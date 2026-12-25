use runique::prelude::*;

// Droit accordé à une personne précise (hors rôle) : un tutorat validé débloque
// des modules sans passer par un rôle Discord. S'ajoute aux droits par rôle.
model! {
    DashboardFeatureUserAccess,
    table: "dashboard_feature_user_accesses",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        feature_key: text [required],

        can_view: bool [default: true],
        can_moderate: bool [default: true],

        source: text [default: "TUTORING"],
        source_id: text [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dashboard_feature_user_accesses_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id, feature_key) as "dashboard_feature_user_accesses_guildId_userId_featureKey_key",
        ],
        indexes: [
            (guild_id, source_id) as "dashboard_feature_user_accesses_guildId_sourceId_idx",
        ],
    },
}
