use runique::prelude::*;

// Note datée posée sur les courbes d'Analytics (« tournoi », « pub sur X »).
// Tout lecteur d'Analytics peut en poser ; l'auteur est affiché.
model! {
    AnalyticsAnnotation,
    table: "analytics_annotations",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD, jour du repère
        date_key: text [required],
        label: text [required],
        author_id: text [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "analytics_annotations_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, date_key) as "analytics_annotations_guildId_dateKey_idx",
        ],
    },
}
