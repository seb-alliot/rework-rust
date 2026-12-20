use runique::prelude::*;

// Fréquence des mots par jour - agrégat anonyme (aucun contenu brut, aucun auteur).
// Alimenté à la volée par le tracker de messages quand wordStatsEnabled est actif.
model! {
    GuildWordStat,
    table: "guild_word_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        word: text [required],
        count: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, date_key, word)],
    },
}
