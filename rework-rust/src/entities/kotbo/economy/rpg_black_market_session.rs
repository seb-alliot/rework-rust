use runique::prelude::*;

// Fenêtre d'ouverture du marché noir, commune à tout le serveur. Les offres, elles,
// sont tirées par membre (voir `RpgBlackMarketOffer`) : deux joueurs ne voient jamais
// la même vitrine, ce qui évite la course au meilleur prix entre membres connectés.
model! {
    RpgBlackMarketSession,
    table: "rpg_market_sessions",
    pk: id => Pk,
    {
        guild_id: text [required],
        opens_at: timestamp_tz [required],
        closes_at: timestamp_tz [required],
        // Renseigné une fois l'annonce publiée, pour ne jamais annoncer deux fois la même session.
        announced_at: timestamp_tz [nullable],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: RpgBlackMarketOffer via session_id as offers,
    },
    meta: {
        indexes: [
            (guild_id, opens_at),
            (guild_id, closes_at),
        ],
    },
}
