use runique::prelude::*;

// Donjon du serveur : une suite de boss du bestiaire à enchaîner sans repos.
model! {
    RpgDungeon,
    table: "rpg_dungeons",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        description: text [default: ""],
        emoji: text [default: "🏰"],
        level_required: int [default: 1],
        energy_cost: int [default: 40],
        // Attente entre deux entrées dans ce donjon, comptée depuis la dernière entrée. 0 = aucune.
        cooldown_hours: int [default: 24],
        // Boss des étages, dans l'ordre, désignés par leur nom comme le reste du bestiaire : un
        // boss global personnalisé par le serveur garde ainsi sa place. Les boss désactivés dans
        // le bestiaire restent jouables ici, ce qui permet des boss propres aux donjons.
        boss_names: array(text) [nullable, default: []],

        // Coffre versé à qui franchit le dernier étage, en plus du butin des boss. L'XP est
        // celle du RPG (`RpgProfile.xp`), jamais celle du module de niveaux du serveur.
        completion_coins: int [default: 0],
        completion_xp: int [default: 0],
        // Objet désigné par son nom, comme les butins.
        completion_item_name: text [nullable],
        completion_title_id: Pk [nullable],
        completion_role_id: text [nullable],

        // Prime du premier joueur du serveur à terminer le donjon, en plus du coffre.
        first_clear_coins: int [default: 0],
        first_clear_xp: int [default: 0],
        first_clear_item_name: text [nullable],
        first_clear_title_id: Pk [nullable],
        first_clear_role_id: text [nullable],
        // Premier vainqueur. Le dashboard peut l'effacer pour remettre la prime en jeu.
        first_clear_user_id: text [nullable],
        first_clear_at: timestamp [nullable],

        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_dungeons_guildId_fkey",
        belongs_to: RpgTitle via completion_title_id [set_null, cascade] as "rpg_dungeons_completionTitleId_fkey",
        belongs_to: RpgTitle via first_clear_title_id [set_null, cascade] as "rpg_dungeons_firstClearTitleId_fkey",
        has_many: RpgDungeonRun via dungeon_id as runs,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "rpg_dungeons_guildId_name_key",
        ],
    },
}
