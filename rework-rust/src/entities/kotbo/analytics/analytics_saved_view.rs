use runique::prelude::*;

// Vue enregistrée d'Analytics : onglet, période, filtres et comparaison, pour
// y revenir en un clic. Privée à son auteur, ou partagée avec l'équipe.
model! {
    AnalyticsSavedView,
    table: "analytics_saved_views",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        name: text [required],
        payload: json [required],
        shared: bool [default: false],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, user_id)],
    },
}
