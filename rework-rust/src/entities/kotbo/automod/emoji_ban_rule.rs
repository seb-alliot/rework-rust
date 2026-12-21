use runique::prelude::*;

// Emoji, sticker ou serveur d'origine interdit, avec sa propre sanction.
model! {
    EmojiBanRule,
    table: "emoji_ban_rules",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // EMOJI (personnalisé) | UNICODE | STICKER | SOURCE_GUILD (tous les emojis et stickers d'un serveur)
        kind: text [required],
        // id de l'emoji / du sticker / du serveur, ou emoji unicode sans sélecteur de variation.
        key: text [required],
        // Nom et image au moment de la règle (affichage seulement).
        name: text [nullable],
        icon_url: text [nullable],
        // DELETE | WARN | TIMEOUT | KICK | SOFTBAN | BAN | JAIL (voir autoSanction).
        action: text [default: "DELETE"],
        duration_min: int [nullable],
        created_by: text [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        unique_together: [
            (guild_id, kind, key) as "emoji_ban_rules_guildId_kind_key_key",
        ],
        indexes: [
            (guild_id) as "emoji_ban_rules_guildId_idx",
        ],
    },
}
