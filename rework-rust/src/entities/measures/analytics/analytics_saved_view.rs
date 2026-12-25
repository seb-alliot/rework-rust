use runique::prelude::*;

// Vue enregistrée d'Analytics : onglet, période, filtres et comparaison, pour
// y revenir en un clic. Privée à son auteur, ou partagée avec l'équipe.
model! {
    AnalyticsSavedView,
    table: "analytics_saved_views",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        name: text [required],
        payload: json_binary [required],
        shared: bool [default: false],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "analytics_saved_views_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id) as "analytics_saved_views_guildId_userId_idx",
        ],
    },
}
