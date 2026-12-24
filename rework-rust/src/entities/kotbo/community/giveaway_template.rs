use runique::prelude::*;

// Modèle de concours réutilisable : lot, duree, récompenses et apparence déjà
// remplis. Un serveur qui relance le même concours chaque semaine n'a plus à
// ressaisir dix champs à chaque fois.
model! {
    GiveawayTemplate,
    table: "giveaway_templates",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],

        name: text [required],

        prize: text [required],
        description: text [nullable],
        winner_count: int [default: 1],
        duration_minutes: int [default: 1440],
        channel_id: text [nullable],

        rpg_xp: int [default: 0],
        rpg_coins: int [default: 0],
        rpg_item_id: text [nullable],
        need_validation: bool [default: false],

        // Voir `Giveaway.ignoreBonuses`.
        ignore_bonuses: bool [default: false],

        // Voir `Giveaway.conditions`. `null` = reprendre le filtre du serveur.
        conditions: json_binary [nullable],

        // Crée un événement planifié Discord à chaque lancement.
        create_discord_event: bool [default: false],

        // Mêmes clefs que `Giveaway.styleOverrides` : apparence propre au modèle.
        style_overrides: json_binary [nullable],

        // Sauvegarde de configuration dont ce modele est le jumeau, nul pour un
        // modele ordinaire. Les deux se reconnaissaient a leur nom : renommer l'un
        // devait renommer l'autre, et un homonyme suffisait a les separer en
        // silence. Efface plutot que supprime avec la sauvegarde : le modele reste
        // lancable, il cesse seulement d'etre un jumeau.
        preset_id: Pk [nullable, unique],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "giveaway_templates_guildId_fkey",
        belongs_to: GiveawayConfigPreset via preset_id [set_null, cascade] as "giveaway_templates_presetId_fkey",
        has_many: ScheduledTask via giveaway_template_id as scheduled_tasks,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "giveaway_templates_guildId_name_key",
        ],
    },
}
