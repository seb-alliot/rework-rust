use runique::prelude::*;

// Ramassage d'un drop par un membre. L'unicité garantit un gain par personne.
//
// La place est réservée avant le versement, qui touche d'autres modules et parfois
// Discord : il ne peut pas tenir dans la même transaction. Un ramassage sans
// `paidAt` est une place prise dont le gain reste à verser, et le cycle des drops
// reprend ceux qu'un redémarrage ou une erreur a laissés en route.
model! {
    DropClaim,
    table: "drop_claims",
    pk: id => Pk,
    {
        drop_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        // Recopié du drop : le journal reste juste si la config change ensuite.
        amount: int [required],

        // Gain versé. Vide = place réservée, versement à reprendre.
        paid_at: timestamp_tz [nullable],
        // Dernière tentative de versement. La reprise la repousse par une écriture
        // conditionnelle avant de verser : deux processus ne reprennent pas le même.
        attempted_at: timestamp_tz [auto_now],
        // Reprises déjà faites par le cycle. Le clic n'en compte pas.
        attempts: int [default: 0],
        // Versement abandonné après trop de reprises en échec : le ramassage n'est plus
        // repris, et la page des drops le signale pour qu'un administrateur s'en occupe.
        abandoned_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],

        // Plafond de ramassages par membre sur 24 h.
        // Reprise des versements restés en suspens.
    },
    relations: {
        belongs_to: Drop via drop_id [cascade],
    },
    meta: {
        unique_together: [(drop_id, user_id)],
        indexes: [
            (guild_id, created_at),
            (guild_id, user_id, created_at),
            (paid_at, abandoned_at, attempted_at),
        ],
    },
}
