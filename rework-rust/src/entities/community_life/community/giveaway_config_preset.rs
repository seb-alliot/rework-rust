use runique::prelude::*;

// Sauvegarde nommée des réglages giveaway d'un serveur.
//
// L'onglet Configuration n'écrivait que `GiveawayConfig`, unique par serveur :
// repasser sur une apparence de fin d'année après l'avoir remplacée imposait
// de ressaisir couleurs, gabarits et conditions de mémoire. Une sauvegarde fige
// l'état d'un instant et se réapplique d'un clic.
model! {
    GiveawayConfigPreset,
    table: "giveaway_config_presets",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        name: text [required],

        // Réglages figés, mêmes clefs que les colonnes de `GiveawayConfig`. Un blob
        // plutôt que trente-cinq colonnes dupliquées : une sauvegarde ne se filtre ni
        // ne se trie sur son contenu, et suivre chaque ajout de réglage dans deux
        // tables les aurait fait diverger. La relecture repasse par la validation de
        // l'API, une sauvegarde ancienne ne peut donc pas écrire n'importe quoi.
        settings: json_binary [required],

        // Modele jumeau, pose a l'enregistrement pour lancer un concours a l'image
        // de cette sauvegarde.

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "giveaway_config_presets_guildId_fkey",
        has_one: GiveawayTemplate via preset_id as template,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "giveaway_config_presets_guildId_name_key",
        ],
    },
}
