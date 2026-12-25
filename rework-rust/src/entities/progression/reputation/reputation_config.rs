use runique::prelude::*;

// Réglages du module, une ligne par serveur, créée à la première sauvegarde.
//
// Pas de champ `enabled` : l'activation passe par la page Modules
// (`isModuleEnabled(guildId, 'reputation')`), aucun service ne lit cette
// table sans passer par cette garde.
model! {
    ReputationConfig,
    table: "reputation_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        // Votes qu'un membre peut donner par jour du serveur.
        daily_limit: int [default: 3],

        // Remercier en réagissant sous un message avec l'un de `reactionEmojis`.
        // Unicode brut ou id d'emoji custom, comme pour Starlight. Chaque emoji est
        // un vote, soumis à l'attente et à la limite du jour.
        reaction_enabled: bool [default: false],
        reaction_emojis: array(text) [nullable, default: []],

        // Gains du membre remercié, par remerciement reçu. `0` = aucun gain ; ils
        // ne sont versés que si le module concerné (Niveaux, Économie) est actif.
        xp_per_rep: int [default: 0],
        coins_per_rep: int [default: 0],

        // Garde-fous du donneur : âge du compte et ancienneté sur le serveur, en
        // jours. `0` = aucune exigence.
        min_account_age_days: int [default: 0],
        min_member_days: int [default: 0],
        // Jours avant de pouvoir remercier à nouveau le même membre. `1` = le
        // lendemain, `0` = aucune attente (plusieurs fois le même jour).
        same_member_cooldown_days: int [default: 1],
        // Rôles qui ne peuvent ni remercier ni être remerciés, salons où l'on ne
        // remercie pas.
        excluded_role_ids: array(text) [nullable, default: []],
        excluded_channel_ids: array(text) [nullable, default: []],

        // Salon où annoncer un palier atteint. Vide = pas d'annonce, le rôle est
        // donné en silence.
        announce_channel_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "reputation_configs_guildId_fkey",
        has_many: ReputationTier via guild_id as tiers,
    },
}
