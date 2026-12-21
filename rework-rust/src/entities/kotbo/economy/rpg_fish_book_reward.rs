use runique::prelude::*;

// Récompense d'un palier du carnet de pêche, réglée par le serveur.
//
// Sans ligne, le palier verse la récompense par défaut du code : une ligne à zéro partout
// est donc la seule façon de le rendre muet.
model! {
    RpgFishBookReward,
    table: "rpg_fishbook_rewards",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Une rareté (COMMON...LEGENDARY) terminée, ou COMPLETE pour le carnet entier.
        tier: text [required],
        coin_reward: int [default: 0],
        xp_reward: int [default: 0],
        // Points de clan, ou XP de guilde selon les équipes du serveur, comme les primes du bestiaire.
        clan_points: int [default: 0],
        // Objet désigné par son nom, comme les butins.
        item_name: text [nullable],
        role_id: text [nullable],
        title_id: Pk [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_fishbook_rewards_guildId_fkey",
        belongs_to: RpgTitle via title_id [set_null, cascade] as "rpg_fishbook_rewards_titleId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, tier) as "rpg_fishbook_rewards_guildId_tier_key",
        ],
    },
}
