use runique::prelude::*;

// Un achat de tickets, avec ce qui a été payé : c'est ce que l'annulation rembourse.
model! {
    LotteryPurchase,
    table: "lottery_purchases",
    columns: camelCase,
    pk: id => Pk,
    {
        lottery_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],
        tickets: int [required],
        // Offre payée, recopiée : le remboursement rend ce qui a été pris, même si
        // l'offre n'existe plus sous cette forme.
        offer: json_binary [required],
        // COINS | ITEM | FREE | CUSTOM, recopié : l'offre gratuite se prend une fois par membre.
        offer_kind: text [required],
        // PAID : tickets comptés. PENDING : billet libre en attente du staff.
        // REJECTED : refusé par le staff, ou resté en attente au tirage ou à l'annulation.
        status: text [default: "PAID"],
        decided_at: timestamp [nullable],
        // Membre du staff qui a accepté ou refusé un billet libre.
        decided_by: text [nullable],
        // Message posé dans le salon des demandes, mis à jour une fois la demande traitée.
        notice_message_id: text [nullable],

        // Rendu au membre à l'annulation. Posé dans la transaction du remboursement.
        refunded_at: timestamp [nullable],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Lottery via lottery_id [cascade, cascade] as "lottery_purchases_lotteryId_fkey",
    },
    meta: {
        indexes: [
            (lottery_id, refunded_at) as "lottery_purchases_lotteryId_refundedAt_idx",
            (lottery_id, status) as "lottery_purchases_lotteryId_status_idx",
            (lottery_id, user_id, offer_kind) as "lottery_purchases_lotteryId_userId_offerKind_idx",
        ],
    },
}
