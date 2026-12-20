use runique::prelude::*;

// Offre personnelle d'un membre pour une session donnée. Le prix remisé est figé au
// tirage : une modification du prix boutique en cours de session ne peut pas rétroactivement
// renchérir ni brader ce qui a été proposé au joueur.
model! {
    RpgBlackMarketOffer,
    table: "rpg_market_offers",
    pk: id => Pk,
    {
        session_id: Pk [required],
        user_id: text [required],
        item_id: Pk [required],
        price: int [required],
        discount: int [required],
        stock: int [default: 1],
        purchased: int [default: 0],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: RpgBlackMarketSession via session_id [cascade],
        belongs_to: RpgItem via item_id [cascade],
    },
    meta: {
        unique_together: [(session_id, user_id, item_id)],
        indexes: [(session_id, user_id)],
    },
}
