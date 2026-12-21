use runique::prelude::*;

// Contenu des messages : ce que les membres postent (types, emojis, stickers,
// GIF, mise en forme). Une ligne par (serveur, jour, salon, membre) pour
// pouvoir filtrer à la fois par salon, catégorie, membre et rôle. Un message
// posté dans un fil compte pour le salon parent (styleThread le distingue).
// Aucun texte ni lien n'est stocké : seulement des compteurs.
model! {
    MessageContentDailyStat,
    table: "message_content_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, channel_id, user_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        channel_id: text [required],
        user_id: text [required],

        messages: int [default: 0],
        with_emoji: int [default: 0],
        with_markdown: int [default: 0],
        with_link: int [default: 0],
        with_media: int [default: 0],
        // Messages ayant reçu au moins une réaction, comptés au jour du message.
        reacted_messages: int [default: 0],

        // Type principal : chaque message compte dans un seul de ces compteurs.
        type_text: int [default: 0],
        type_image: int [default: 0],
        type_gif: int [default: 0],
        type_video: int [default: 0],
        type_sticker: int [default: 0],
        type_file: int [default: 0],
        type_audio: int [default: 0],
        // message vocal Discord
        type_voice: int [default: 0],
        type_poll: int [default: 0],
        type_link: int [default: 0],
        type_forward: int [default: 0],

        style_reply: int [default: 0],
        style_mention: int [default: 0],
        style_thread: int [default: 0],
        style_edited: int [default: 0],
        emoji_only: int [default: 0],
        // moins de 20 caractères
        len_short: int [default: 0],
        len_medium: int [default: 0],
        // plus de 200 caractères
        len_long: int [default: 0],

        // Messages utilisant chaque style markdown (un message peut en cumuler).
        md_bold: int [default: 0],
        md_italic: int [default: 0],
        md_underline: int [default: 0],
        md_strike: int [default: 0],
        md_spoiler: int [default: 0],
        md_inline_code: int [default: 0],
        md_code_block: int [default: 0],
        md_quote: int [default: 0],
        md_heading: int [default: 0],
        md_list: int [default: 0],
        md_masked_link: int [default: 0],
        md_subtext: int [default: 0],

        // Occurrences d'emojis dans les messages.
        emoji_unicode: int [default: 0],
        emoji_guild: int [default: 0],
        emoji_external: int [default: 0],
        emoji_animated: int [default: 0],

        sticker_guild: int [default: 0],
        sticker_external: int [default: 0],
        sticker_standard: int [default: 0],

        gif_tenor: int [default: 0],
        gif_giphy: int [default: 0],
        gif_upload: int [default: 0],
        gif_other: int [default: 0],

        // Réactions posées par ce membre dans ce salon.
        react_unicode: int [default: 0],
        react_guild: int [default: 0],
        react_external: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "message_content_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, date_key) as "message_content_daily_stats_guildId_userId_dateKey_idx",
        ],
    },
}
