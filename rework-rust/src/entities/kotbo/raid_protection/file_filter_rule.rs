use runique::prelude::*;

// Règle d'extensions de fichiers propre à un salon, un fil ou une catégorie.
// La plus précise l'emporte ; une extension qu'aucune règle ne nomme passe.
model! {
    FileFilterRule,
    table: "file_filter_rules",
    pk: id => Pk,
    {
        guild_id: text [required],
        // salon, fil ou catégorie
        target_id: text [required],
        // CHANNEL | CATEGORY
        target_type: text [default: "CHANNEL"],
        // BLACKLIST | WHITELIST
        mode: text [default: "BLACKLIST"],
        groups: json [default: "[]"],
        extensions: json [default: "[]"],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, target_id)],
    },
}
