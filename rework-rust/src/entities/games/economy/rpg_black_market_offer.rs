use runique::prelude::*;

// Offre personnelle d'un membre pour une session donnée. Le prix remisé est figé au
// tirage : une modification du prix boutique en cours de session ne peut pas rétroactivement
// renchérir ni brader ce qui a été proposé au joueur.
model! {
    RpgBlackMarketOffer,
    table: "rpg_black_market_offers",
    columns: camelCase,
    pk: id => Pk,
    {
        session_id: Pk [required],
        user_id: text [required],
        item_id: Pk [required],
        price: int [required],
        discount: int [required],
        stock: int [default: 1],
        purchased: int [default: 0],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: RpgBlackMarketSession via session_id [cascade, cascade] as "rpg_black_market_offers_sessionId_fkey",
        belongs_to: RpgItem via item_id [cascade, cascade] as "rpg_black_market_offers_itemId_fkey",
    },
    meta: {
        unique_together: [
            (session_id, user_id, item_id) as "rpg_black_market_offers_sessionId_userId_itemId_key",
        ],
        indexes: [
            (session_id, user_id) as "rpg_black_market_offers_sessionId_userId_idx",
        ],
    },
}
