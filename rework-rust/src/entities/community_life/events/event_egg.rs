use runique::prelude::*;

// Œuf posé par la chasse aux œufs. Le premier clic le prend par une écriture
// conditionnelle sur `foundById` : deux clics simultanés n'ont qu'un gagnant.
model! {
    EventEgg,
    table: "event_eggs",
    columns: camelCase,
    pk: id => Pk,
    {
        event_id: Pk [required],
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        golden: bool [default: false],
        // Montant tiré à la pose, recopié pour qu'un réglage changé ensuite ne modifie pas l'annonce.
        amount: int [required],
        found_by_id: text [nullable],
        found_at: timestamp [nullable],
        expires_at: timestamp [required],
        // Posée quand le message a été retiré ou clos : le balayage ne le reprend plus.
        closed_at: timestamp [nullable],

        created_at: timestamp [auto_now],

        // Dernier œuf d'une chasse, pour planifier le suivant.
        // Balayage des œufs envolés.
    },
    relations: {
        belongs_to: Event via event_id [cascade, cascade] as "event_eggs_eventId_fkey",
    },
    meta: {
        indexes: [
            (event_id, created_at) as "event_eggs_eventId_createdAt_idx",
            (closed_at, expires_at) as "event_eggs_closedAt_expiresAt_idx",
        ],
    },
}
