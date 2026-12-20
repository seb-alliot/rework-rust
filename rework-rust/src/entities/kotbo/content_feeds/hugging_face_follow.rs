use runique::prelude::*;

// Suivi Hugging Face : un dépôt (modèle, dataset, space) et ses commits, ou un
// auteur et les dépôts qu'il publie.
model! {
    HuggingFaceFollow,
    table: "huggingface_follows",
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
        last_created_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, kind, target)],
        indexes: [(kind, target)],
    },
}
