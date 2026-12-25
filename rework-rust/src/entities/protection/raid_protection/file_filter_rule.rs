use runique::prelude::*;

// Règle d'extensions de fichiers propre à un salon, un fil ou une catégorie.
// La plus précise l'emporte ; une extension qu'aucune règle ne nomme passe.
model! {
    FileFilterRule,
    table: "file_filter_rules",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // salon, fil ou catégorie
        target_id: text [required],
        // CHANNEL | CATEGORY
        target_type: text [default: "CHANNEL"],
        // BLACKLIST | WHITELIST
        mode: text [default: "BLACKLIST"],
        groups: array(text) [nullable, default: []],
        extensions: array(text) [nullable, default: []],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "file_filter_rules_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, target_id) as "file_filter_rules_guildId_targetId_key",
        ],
    },
}
