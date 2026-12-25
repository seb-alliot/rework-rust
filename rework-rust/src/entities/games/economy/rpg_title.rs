use runique::prelude::*;

// Titre du RPG, propre à un serveur.
//
// Un titre s'affiche en haut de la carte du personnage et peut accorder des statistiques.
// Seul le titre porté compte (`RpgProfile.activeTitleId`) : les autres restent dans la
// collection du joueur, prêts à être portés.
model! {
    RpgTitle,
    table: "rpg_titles",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [default: ""],
        // Couleur d'affichage sur la carte, en hexadécimal.
        color: text [default: "#fbbf24"],

        attack_bonus: int [default: 0],
        defense_bonus: int [default: 0],
        speed_bonus: int [default: 0],
        health_bonus: int [default: 0],
        // Chance de coup critique ajoutée, en points de pourcentage.
        crit_bonus: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_titles_guildId_fkey",
        has_many: RpgProfile via active_title_id as wearers,
        has_many: RpgMonster via first_kill_title_id as first_kill_monsters,
        has_many: RpgMonster via win_title_id as win_monsters,
        has_many: RpgProfileTitle via title_id as owners,
        has_many: RpgFishBookReward via title_id as fish_book_rewards,
        has_many: RpgDungeon via completion_title_id as dungeon_completions,
        has_many: RpgDungeon via first_clear_title_id as dungeon_first_clears,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "rpg_titles_guildId_name_key",
        ],
    },
}
