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
        // Message of the last number accepted: edited or deleted, the bot recalls the count.
        counting_last_message_id: text [nullable],
        one_word_story_last_user_id: text [nullable],
        // The current story, emptied when a full stop publishes it.
        one_word_story_text: text [default: ""],
        one_word_story_author_ids: array(text) [nullable, default: []],
        guess_number_target: int [default: 0],
        word_chain_last_word: text [nullable],
        word_chain_last_user_id: text [nullable],
        word_chain_length: int [default: 0],
        word_chain_record: int [default: 0],
        // Rébus courant, ex. "🦁👑" - résolu contre `emojiRiddleAnswer` (JSON des réponses acceptées).
        emoji_riddle_emojis: text [nullable],
        emoji_riddle_answer: text [nullable],
        // A riddle is only skipped after a delay.
        emoji_riddle_started_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_game_states_guildId_fkey",
    },
}
