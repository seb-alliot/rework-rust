use runique::prelude::*;

// Avancement d'un membre.
//
// Sur une quête d'équipe, cette ligne porte sa contribution et jamais une récompense : c'est
// elle qui rend le partage au prorata calculable et vérifiable, comme les assauts le font
// pour un raid.
model! {
    RpgQuestProgress,
    table: "rpg_quest_progress",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        quest_id: Pk [required],
        user_id: text [required],

        // Numéro de fenêtre depuis l'époque, `floor(maintenant / duree)`.
        window_key: text [required],

        // Équipe pour laquelle la contribution a été faite, chaîne vide sur une quête personnelle.
        //
        // Elle fait partie de la clé : un membre qui change de clan en cours de fenêtre ouvre une
        // nouvelle ligne, et ce qu'il avait apporté reste acquis à son ancienne équipe. Une
        // colonne facultative n'aurait pas pu servir de clé, Postgres tenant deux NULL pour
        // distincts.
        team_key: text [default: ""],

        current: int [default: 0],
        target: int [required],
        // IN_PROGRESS | COMPLETED | CLAIMED
        status: text [default: "IN_PROGRESS"],

        // Nombre de fois que la quête a été payée sur la fenêtre : une quête répétable repart à
        // zéro à chaque versement, et son compteur seul ne dirait plus rien de ce qu'elle a rendu.
        completions: int [default: 0],

        completed_at: timestamp [nullable],
        claimed_at: timestamp [nullable],

        updated_at: timestamp [auto_now_update],

        // Le verrou de 24 h cherche le dernier versement d'un joueur sur une quête, toutes
        // fenêtres confondues : sans cet index, il balaierait la table à chaque action de jeu.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_quest_progress_guildId_fkey",
        belongs_to: RpgQuest via quest_id [cascade, cascade] as "rpg_quest_progress_questId_fkey",
    },
    meta: {
        unique_together: [
            (quest_id, user_id, window_key, team_key) as "rpg_quest_progress_questId_userId_windowKey_teamKey_key",
        ],
        indexes: [
            (guild_id, user_id, window_key) as "rpg_quest_progress_guildId_userId_windowKey_idx",
            (quest_id, window_key, team_key) as "rpg_quest_progress_questId_windowKey_teamKey_idx",
            (quest_id, user_id, claimed_at) as "rpg_quest_progress_questId_userId_claimedAt_idx",
        ],
    },
}
