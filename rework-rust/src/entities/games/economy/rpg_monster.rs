use runique::prelude::*;

model! {
    RpgMonster,
    table: "rpg_monsters",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global (monstres par défaut)
        guild_id: text [nullable],
        name: text [required],
        description: text [required],
        emoji: text [default: "👹"],
        // Drawing chosen in the dashboard (NULL = the one its name suggests).
        artwork: text [nullable],

        level: int [default: 1],
        health: int [default: 50],
        attack: int [default: 8],
        defense: int [default: 5],
        speed: int [default: 5],

        xp_reward: int [default: 20],
        coin_reward: int [default: 10],

        // Drops possibles : [{ itemName, emoji, chance (0-1), coinBonus? }]
        drops: json_binary [default: "[]"],

        is_boss: bool [default: false],
        boss_respawn_hours: int [nullable],

        // Points de clan versés au vainqueur, quand le pont RPG vers les clans est
        // ouvert (`Guild.clanPointsFromRpg`). À zéro, la créature ne rapporte rien
        // au classement des clans.
        clan_points: int [default: 0],

        // Prime versée au premier joueur du serveur qui abat la créature, en plus du butin
        // ordinaire. `firstKillItemName` désigne l'objet par son nom, comme les butins ;
        // `firstKillClanPoints` va au clan, ou à la guilde du jeu, comme `clanPoints`.
        first_kill_coin_reward: int [default: 0],
        first_kill_xp_reward: int [default: 0],
        first_kill_item_name: text [nullable],
        first_kill_clan_points: int [default: 0],
        // Rôle Discord offert au premier vainqueur. Propre au serveur : il ne voyage pas dans
        // l'export du bestiaire.
        first_kill_role_id: text [nullable],
        // Titre offert au premier vainqueur, et titre gagné par tout joueur qui abat la
        // créature. Titres du serveur uniquement : un monstre livré de base en reçoit un
        // via sa copie locale, comme pour toute autre personnalisation.
        first_kill_title_id: Pk [nullable],
        win_title_id: Pk [nullable],

        // Un monstre global désactivé par un serveur est remplacé par une copie locale
        // portant le même nom avec `enabled = false` : le catalogue global reste intact.
        enabled: bool [default: true],
    },
    relations: {
        belongs_to: RpgTitle via first_kill_title_id [set_null, cascade] as "rpg_monsters_firstKillTitleId_fkey",
        belongs_to: RpgTitle via win_title_id [set_null, cascade] as "rpg_monsters_winTitleId_fkey",
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_monsters_guildId_fkey",
        has_many: RpgBattle via monster_id as battles,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "rpg_monsters_guildId_name_key",
        ],
    },
}
