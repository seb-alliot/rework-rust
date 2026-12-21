use runique::prelude::*;

// Avancement d'un joueur dans la campagne.
//
// La campagne est LINEAIRE : une seule etape active a la fois, ce que decrivent
// `chapterId` + `stepIndex`. Un modele a etapes paralleles demanderait une table par
// etape pour un scenario que personne n'a demande.
//
// Le contenu (chapitres, etapes, recompenses) est statique cote bot : `chapterId` refere
// le catalogue sans cle etrangere, et un chapitre retire laisse une progression inerte
// que la lecture sait reprendre au chapitre suivant.
model! {
    RpgCampaignProgress,
    table: "rpg_campaign_progress",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],

        // Chapitre en cours. Vide quand la campagne est terminee.
        chapter_id: text [required],
        // Index de l'etape en cours dans ce chapitre.
        step_index: int [default: 0],
        // Avancement sur l'objectif de l'etape en cours.
        counter: int [default: 0],

        // Chapitres deja boucles, pour l'affichage et pour ne pas les rejouer.
        completed_chapters: array(text) [nullable, default: []],

        started_at: timestamp [auto_now],
        completed_at: timestamp [nullable],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_campaign_progress_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "rpg_campaign_progress_guildId_userId_key",
        ],
        indexes: [
            (guild_id) as "rpg_campaign_progress_guildId_idx",
        ],
    },
}
