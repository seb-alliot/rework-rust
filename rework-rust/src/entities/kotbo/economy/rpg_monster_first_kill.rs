use runique::prelude::*;

// Premier joueur du serveur à avoir abattu une créature.
//
// La créature est désignée par son nom, pas par son identifiant : personnaliser un monstre
// livré de base en crée une copie locale d'un autre identifiant, et le record ne doit pas
// repartir de zéro pour autant. L'unicité (serveur, nom) arbitre deux victoires simultanées.
model! {
    RpgMonsterFirstKill,
    table: "rpg_monster_first_kills",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        monster_name: text [required],
        user_id: text [required],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: RpgProfile via (guild_id, user_id) to (guild_id, user_id) [cascade, cascade] as "rpg_monster_first_kills_guildId_userId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, monster_name) as "rpg_monster_first_kills_guildId_monsterName_key",
        ],
    },
}
