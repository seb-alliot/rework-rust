use runique::prelude::*;

// Fenêtre d'ouverture du marché noir, commune à tout le serveur. Les offres, elles,
// sont tirées par membre (voir `RpgBlackMarketOffer`) : deux joueurs ne voient jamais
// la même vitrine, ce qui évite la course au meilleur prix entre membres connectés.
model! {
    RpgBlackMarketSession,
    table: "rpg_black_market_sessions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        opens_at: timestamp [required],
        closes_at: timestamp [required],
        // Renseigné une fois l'annonce publiée, pour ne jamais annoncer deux fois la même session.
        announced_at: timestamp [nullable],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_black_market_sessions_guildId_fkey",
        has_many: RpgBlackMarketOffer via session_id as offers,
    },
    meta: {
        indexes: [
            (guild_id, opens_at) as "rpg_black_market_sessions_guildId_opensAt_idx",
            (guild_id, closes_at) as "rpg_black_market_sessions_guildId_closesAt_idx",
        ],
    },
}
