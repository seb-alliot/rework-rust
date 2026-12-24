use runique::prelude::*;

model! {
    CustomEventRegistration,
    table: "custom_event_registrations",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        username: text [nullable],
        user_tag: text [nullable],

        // Réponses au formulaire si un formulaire était lié
        form_data: json_binary [nullable],

        // Tournoi : tête de série posée à la génération de l'arbre (1 = la meilleure).
        // null tant que l'arbre n'est pas généré ; un numéro absent devient une exemption.
        seed: int [nullable],
        // Tournoi par équipes : l'inscrit est le capitaine, ses coéquipiers à côté.
        team_name: text [nullable],
        team_member_ids: array(text) [nullable, default: []],
        // Invited by the captain, no answer yet.
        pending_member_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "custom_event_registrations_eventId_fkey",
    },
    meta: {
        unique_together: [
            (event_id, user_id) as "custom_event_registrations_eventId_userId_key",
        ],
        indexes: [
            (event_id) as "custom_event_registrations_eventId_idx",
            (guild_id, user_id) as "custom_event_registrations_guildId_userId_idx",
        ],
    },
}
