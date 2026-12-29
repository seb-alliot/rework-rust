use runique::prelude::*;

// The words already played in the current chain, without accents nor capitals.
model! {
    FunWordChainWord,
    table: "fun_word_chain_words",
    columns: camelCase,
    pk: (guild_id, word),
    {
        guild_id: text [required],
        word: text [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_word_chain_words_guildId_fkey",
    },
}
