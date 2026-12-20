use runique::prelude::*;

model! {
    CustomEventRegistration,
    table: "custom_event_registrations",
    pk: id => Pk,
    {
        event_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        username: text [nullable],
        user_tag: text [nullable],

        // Réponses au formulaire si un formulaire était lié
        form_data: json [nullable],

        // Tournoi : tête de série posée à la génération de l'arbre (1 = la meilleure).
        // null tant que l'arbre n'est pas généré ; un numéro absent devient une exemption.
        seed: int [nullable],
        // Tournoi par équipes : l'inscrit est le capitaine, ses coéquipiers à côté.
        team_name: text [nullable],
        team_member_ids: json [default: "[]"],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Event via event_id [cascade],
    },
    meta: {
        unique_together: [(event_id, user_id)],
        indexes: [
            (event_id),
            (guild_id, user_id),
        ],
    },
}
