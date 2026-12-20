use runique::prelude::*;

model! {
    Notification,
    table: "notifications",
    pk: id => Pk,
    {
        guild_id: text [required],
        // Utilisateur cible (Discord ID)
        user_id: text [required],

        // Type précis (catalogue NOTIFICATION_KINDS de @kotbo/contracts) et sa famille,
        // copiée ici pour filtrer la boîte sans relire le catalogue.
        kind: text [default: "system.generic"],
        category: text [default: "system"],

        title: text [required],
        message: text [required],
        // Gravité : INFO, SUCCESS, WARNING, ERROR, CRITICAL
        notification_type: text [default: "INFO"],
        // Lien vers la page concernée (ex: /absences)
        link: text [nullable],
        // Qui a déclenché la notification (Discord ID), si quelqu'un
        actor_id: text [nullable],
        // Les notifications non lues de même clé se fondent en une seule (`count`).
        group_key: text [nullable],
        count: int [default: 1],
        // Contexte pour les actions rapides (ex: { absenceId })
        data: json [nullable],
        is_read: bool [default: false],
        archived_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // Boîte multi-serveurs : toutes les notifications d'une personne, récentes d'abord.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, user_id, is_read),
            (user_id, archived_at, updated_at),
            (guild_id, user_id, group_key),
        ],
    },
}
