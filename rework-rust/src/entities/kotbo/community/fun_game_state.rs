use runique::prelude::*;

model! {
    FunGameState,
    table: "fun_game_states",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        counting_current: int [default: 0],
        counting_last_user_id: text [nullable],
        // Plus haut nombre jamais atteint, conservé à travers les remises à zéro.
        counting_record: int [default: 0],
        counting_updated_at: timestamp [nullable],
        // Message d'état reposté en bas du salon de comptage, supprimé à chaque nouvelle version.
        counting_status_message_id: text [nullable],
        one_word_story_last_user_id: text [nullable],
        guess_number_target: int [default: 0],
        word_chain_last_word: text [nullable],
        word_chain_last_user_id: text [nullable],
        // Rébus courant, ex. "🦁👑" - résolu contre `emojiRiddleAnswer` (JSON des réponses acceptées).
        emoji_riddle_emojis: text [nullable],
        emoji_riddle_answer: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_game_states_guildId_fkey",
    },
}
