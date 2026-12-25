use runique::prelude::*;

// Suivi Hugging Face : un dépôt (modèle, dataset, space) et ses commits, ou un
// auteur et les dépôts qu'il publie.
model! {
    HuggingFaceFollow,
    table: "huggingface_follows",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // MODEL, DATASET, SPACE (commits d'un dépôt) ou AUTHOR (nouveaux dépôts).
        kind: text [required],
        // `owner/nom` pour un dépôt, nom d'utilisateur ou d'organisation pour un auteur.
        target: text [required],

        discord_channel_id: text [nullable],
        mention: text [nullable],
        message: text [nullable],

        // Dernier commit vu (dépôt) ou date de création du dernier dépôt vu (auteur).
        last_commit_id: text [nullable],
        last_created_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "huggingface_follows_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, kind, target) as "huggingface_follows_guildId_kind_target_key",
        ],
        indexes: [
            (kind, target) as "huggingface_follows_kind_target_idx",
        ],
    },
}
