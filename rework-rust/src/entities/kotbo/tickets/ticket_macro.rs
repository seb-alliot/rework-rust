use runique::prelude::*;

// Reponse pre-ecrite que le staff insere dans un ticket en un clic.
//
// Une macro peut aussi agir : fermer le ticket, requalifier son type, poser un
// role, declencher l'enquete de satisfaction. Les compteurs d'usage servent au
// classement dans le selecteur - une macro qu'on n'utilise jamais descend.
model! {
    TicketMacro,
    table: "ticket_macros",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        // Regroupement libre affiche dans le selecteur Discord.
        category: text [nullable],
        emoji: text [nullable],
        // Texte insere. Accepte {user}, {staff}, {ticket_id}, {ticket_channel}, {ticket_link}, {ticket_type}, {server}.
        content: text [required],
        enabled: bool [default: true],
        // Ordre d'affichage a usage egal. Plus petit = plus haut.
        position: int [default: 0],

        // Types de ticket auxquels la macro s'applique. Vide = tous.
        ticket_type_ids: json [default: "[]"],
        // Roles staff autorises a l'utiliser. Vide = tout le staff du ticket.
        allowed_role_ids: json [default: "[]"],

        // Mots-cles qui font proposer la macro au staff a l'ouverture du ticket.
        keywords: json [default: "[]"],
        // Postee automatiquement a l'ouverture, sans intervention du staff.
        auto_send_on_open: bool [default: false],

        // ── Actions attachees ──────────────────────────────────────────────────────
        // Appliquees apres l'envoi du message, dans cet ordre.
        set_ticket_type_id: text [nullable],
        add_role_id: text [nullable],
        remove_role_id: text [nullable],
        request_satisfaction: bool [default: false],
        // Ferme le ticket. Applique en dernier : les autres actions ont besoin
        // que le ticket soit encore ouvert.
        close_ticket: bool [default: false],

        usage_count: int [default: 0],
        last_used_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, enabled),
            (guild_id, position),
        ],
    },
}
