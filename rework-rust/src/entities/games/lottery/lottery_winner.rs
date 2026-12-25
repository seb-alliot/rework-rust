use runique::prelude::*;

// Gagnant d'un rang, et la remise de son lot.
//
// Les lots en base (pièces, objets) sont remis dans la transaction qui pose `paidAt`.
// Un rôle passe par Discord : un refus laisse le lot en attente, repris par le cycle
// jusqu'à `LOTTERY_PAYOUT_MAX_ATTEMPTS`. Un lot libre attend que le staff le marque remis.
model! {
    LotteryWinner,
    table: "lottery_winners",
    columns: camelCase,
    pk: id => Pk,
    {
        lottery_id: Pk [required],
        guild_id: text [required],
        rank: int [required],
        user_id: text [required],
        // Lot recopié du tirage : le modifier ensuite ne change pas ce qui a été gagné.
        prize: json_binary [required],
        // COINS | ITEM | ROLE | CUSTOM, recopié pour que la reprise écarte les lots libres.
        prize_kind: text [required],
        // Gagnants précédents de ce rang, remplacés par un nouveau tirage : ils n'y reviennent pas.
        replaced_user_ids: array(text) [nullable, default: []],

        paid_at: timestamp [nullable],
        attempts: int [default: 0],
        attempted_at: timestamp [auto_now],
        // Dernier motif d'échec (`member_left`, `role_blocked`, `item_gone`, `error`).
        failure: text [nullable],

        created_at: timestamp [auto_now],

        // Reprise des lots restés en attente.
    },
    relations: {
        belongs_to: Lottery via lottery_id [cascade, cascade] as "lottery_winners_lotteryId_fkey",
    },
    meta: {
        unique_together: [
            (lottery_id, rank) as "lottery_winners_lotteryId_rank_key",
        ],
        indexes: [
            (paid_at, prize_kind, attempts) as "lottery_winners_paidAt_prizeKind_attempts_idx",
        ],
    },
}
