use runique::prelude::*;

// Trace d'un bilan hebdomadaire publié, pour ne jamais le publier deux fois.
//
// Le QG est un salon de discussion : republier après un redémarrage y laisserait deux
// bilans à quelques minutes d'écart, au milieu d'une conversation. La ligne est écrite
// avant l'envoi, comme pour l'annonce du raid - au pire un bilan manque, jamais un doublon.
model! {
    ClanWeeklyDigest,
    table: "clan_weekly_digests",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        clan_id: Pk [required],
        // Semaine visée, au format `AAAA-Www` sur le fuseau du serveur.
        week_key: text [required],
        posted_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_weekly_digests_guildId_fkey",
        belongs_to: Clan via clan_id [cascade, cascade] as "clan_weekly_digests_clanId_fkey",
    },
    meta: {
        unique_together: [
            (clan_id, week_key) as "clan_weekly_digests_clanId_weekKey_key",
        ],
        indexes: [
            (guild_id, week_key) as "clan_weekly_digests_guildId_weekKey_idx",
        ],
    },
}
