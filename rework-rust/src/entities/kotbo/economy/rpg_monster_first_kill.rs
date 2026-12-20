use runique::prelude::*;

// Premier joueur du serveur à avoir abattu une créature.
//
// La créature est désignée par son nom, pas par son identifiant : personnaliser un monstre
// livré de base en crée une copie locale d'un autre identifiant, et le record ne doit pas
// repartir de zéro pour autant. L'unicité (serveur, nom) arbitre deux victoires simultanées.
model! {
    RpgMonsterFirstKill,
    table: "rpg_monster_first_kills",
    pk: id => Pk,
    {
        guild_id: text [required],
        monster_name: text [required],
        user_id: text [required],
        created_at: timestamp_tz [auto_now],

        profile_id: Pk [required],
    },
    relations: {
        belongs_to: RpgProfile via profile_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, monster_name)],
    },
}
