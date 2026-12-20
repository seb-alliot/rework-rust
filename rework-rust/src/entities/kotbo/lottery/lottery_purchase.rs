use runique::prelude::*;

// Un achat de tickets, avec ce qui a été payé : c'est ce que l'annulation rembourse.
model! {
    LotteryPurchase,
    table: "lottery_purchases",
    pk: id => Pk,
    {
        lottery_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        tickets: int [required],
        // Offre payée, recopiée : le remboursement rend ce qui a été pris, même si
        // l'offre n'existe plus sous cette forme.
        offer: json [required],
        // COINS | ITEM | FREE | CUSTOM, recopié : l'offre gratuite se prend une fois par membre.
        offer_kind: text [required],
        // PAID : tickets comptés. PENDING : billet libre en attente du staff.
        // REJECTED : refusé par le staff, ou resté en attente au tirage ou à l'annulation.
        status: text [default: "PAID"],
        decided_at: timestamp_tz [nullable],
        // Membre du staff qui a accepté ou refusé un billet libre.
        decided_by: text [nullable],
        // Message posé dans le salon des demandes, mis à jour une fois la demande traitée.
        notice_message_id: text [nullable],

        // Rendu au membre à l'annulation. Posé dans la transaction du remboursement.
        refunded_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Lottery via lottery_id [cascade],
    },
    meta: {
        indexes: [
            (lottery_id, refunded_at),
            (lottery_id, status),
            (lottery_id, user_id, offer_kind),
        ],
    },
}
