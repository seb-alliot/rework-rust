use runique::prelude::*;

// Nœud d'arbre de compétences acheté par un joueur.
//
// L'arbre lui-même est du contenu statique (`rpgSkillTree.ts`) : seule la progression
// vit en base. `nodeId` référence donc le catalogue, sans clé étrangère - un nœud retiré
// du catalogue laisse une ligne inerte, que la lecture ignore, plutôt qu'une contrainte
// qui ferait échouer la migration de tout un serveur.
model! {
    RpgSkillUnlock,
    table: "rpg_skill_unlocks",
    columns: camelCase,
    pk: id => Pk,
    {
        rpg_profile_id: Pk [required],
        node_id: text [required],
        // Rang atteint sur ce nœud, de 1 à `maxRank`. Les nœuds à rang unique valent 1.
        rank: int [default: 1],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: RpgProfile via rpg_profile_id [cascade, cascade] as "rpg_skill_unlocks_rpgProfileId_fkey",
    },
    meta: {
        unique_together: [
            (rpg_profile_id, node_id) as "rpg_skill_unlocks_rpgProfileId_nodeId_key",
        ],
        indexes: [
            (rpg_profile_id) as "rpg_skill_unlocks_rpgProfileId_idx",
        ],
    },
}
