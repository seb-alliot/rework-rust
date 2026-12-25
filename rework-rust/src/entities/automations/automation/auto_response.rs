use runique::prelude::*;

model! {
    AutoResponse,
    table: "auto_responses",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // MESSAGE, FORM, TICKET
        trigger_type: text [default: "MESSAGE"],
        trigger: text [required],
        // Text or JSON embed
        response: text [nullable],
        // EXACT, CONTAINS, REGEX
        match_type: text [default: "CONTAINS"],
        enabled: bool [default: true],
        role_id_to_add: text [nullable],
        role_id_to_remove: text [nullable],
        delete_trigger: bool [default: false],
        close_ticket: bool [default: false],
        reject_form: bool [default: false],

        // Filtres de déclenchement
        // Rôles autorisés (vide = tous)
        allowed_role_ids: array(text) [nullable, default: []],
        // Rôles interdits
        banned_role_ids: array(text) [nullable, default: []],
        // Salons autorisés (vide = tous)
        allowed_channel_ids: array(text) [nullable, default: []],
        // Salons interdits
        banned_channel_ids: array(text) [nullable, default: []],

        // Formulaire (si triggerType == FORM)
        form_id: text [nullable],
        form_question_label: text [nullable],

        // Ticket (si triggerType == TICKET)
        ticket_type_id: text [nullable],
        // "reason", "description" ou label du champ
        ticket_question_label: text [nullable],

        // Réactions et Actions complexes
        reactions: array(text) [nullable, default: []],
        actions: json_binary [nullable],

        // Destination du message de réponse : DM (défaut), CHANNEL (salon du déclencheur), SPECIFIC_CHANNEL (salon choisi)
        response_destination: text [default: "DM"],
        // salon cible si responseDestination == SPECIFIC_CHANNEL
        response_channel_id: text [nullable],
        // relaie aussi la réponse sur le serveur staff lié (si disponible)
        relay_to_staff_server: bool [default: false],

        // Délai entre deux déclenchements sur un message (0 = aucun), par salon ou par membre
        cooldown_seconds: int [default: 0],
        // CHANNEL, MEMBER
        cooldown_scope: text [default: "CHANNEL"],

        // Pour repérer les réponses qui ne servent plus
        usage_count: int [default: 0],
        last_used_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "auto_responses_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id) as "auto_responses_guildId_idx",
        ],
    },
}
