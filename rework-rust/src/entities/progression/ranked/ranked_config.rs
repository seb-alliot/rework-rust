use runique::prelude::*;

model! {
    RankedConfig,
    table: "ranked_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],

        // RP accordés par point d'XP. 0 = aucun gain d'activité.
        rp_per_xp: float [default: 0.35],
        // RP par réaction ajoutée (source non couverte par le pipeline d'XP).
        reaction_rp: int [default: 2],
        // Réactions créditées par jour et par membre. 0 = illimité.
        reaction_daily_cap: int [default: 15],
        // Plafond de RP gagnable par jour et par membre. 0 = illimité.
        daily_rp_cap: int [default: 0],

        // --- Séries ---
        streak_enabled: bool [default: true],
        // Bonus de RP par jour de série, à partir du 2e jour.
        streak_bonus_per_day: float [default: 0.05],
        streak_max_bonus: float [default: 0.5],
        // Jours d'absence rattrapables si le membre a des gels en réserve.
        streak_grace_days: int [default: 1],
        // Gels regarnis chaque semaine, plafonnés par `streakMaxFreezes`.
        streak_weekly_freezes: int [default: 1],
        streak_max_freezes: int [default: 2],

        // --- Decay ---
        decay_enabled: bool [default: false],
        decay_grace_days: int [default: 3],
        decay_rp_per_day: int [default: 25],
        decay_percent_per_day: float [default: 0],
        // Palier sous lequel le decay ne fait plus descendre. null = jusqu'à 0.
        decay_floor_tier_key: text [nullable],

        // --- Paliers & rôles ---
        // Échelle personnalisée. null = échelle par défaut de @kotbo/shared.
        ladder: json_binary [nullable],

        // Réglages du générateur d'échelle (`generateRankedLadder`). L'échelle
        // ci-dessus reste la source de vérité : ces colonnes ne servent qu'à rouvrir
        // les curseurs du dashboard sur les valeurs qui l'ont produite. Une échelle
        // retouchée à la main ne correspond plus à la courbe, et le dashboard le dit.
        // Nombre de paliers, donc de rôles de palier à tenir.
        ladder_tier_count: int [default: 19],
        // RP du deuxième palier : l'écart de départ avant élargissement.
        ladder_base_rp: int [default: 250],
        // Élargissement des écarts à mesure qu'on monte. 1 = écarts constants.
        ladder_exponent: float [default: 1.35],
        // Divisions par famille (Bronze I, II, III). 1 = un palier par famille.
        ladder_divisions: int [default: 3],

        tier_roles_enabled: bool [default: false],
        // Retirer le rôle de l'ancien palier lors d'un changement.
        tier_roles_exclusive: bool [default: true],

        // --- Annonces ---
        announce_channel_id: text [nullable],
        announce_promotions: bool [default: true],
        announce_demotions: bool [default: false],
        // Message de promotion. null = texte par défaut, traduit dans la langue du
        // serveur. Variables : {user} {tier} {from} {rp}.
        announce_promotion_message: text [nullable],
        // Message de rétrogradation, mêmes variables. null = texte par défaut.
        announce_demotion_message: text [nullable],

        // Participation au classement global inter-serveurs.
        global_leaderboard: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ranked_configs_guildId_fkey",
    },
}
