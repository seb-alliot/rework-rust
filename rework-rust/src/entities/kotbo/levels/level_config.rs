use runique::prelude::*;

model! {
    LevelConfig,
    table: "level_configs",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        xp_min: int [default: 15],
        xp_max: int [default: 25],
        cooldown_seconds: int [default: 60],
        vocal_xp_per_min: int [default: 5],
        // null = same channel, "DM" = DM, or specific channel ID
        level_up_channel_id: text [nullable],
        level_up_message: text [default: "Félicitations {user} ! Tu passes au niveau **{level}** ! 🎉"],
        stack_rewards: bool [default: false],
        ignored_channels: array(text) [nullable, default: []],
        ignored_roles: array(text) [nullable, default: []],
        xp_multipliers: json_binary [nullable],

        // Bonus d'XP selon la longueur du message : plus un message est long, plus
        // le gain est multiplié, jusqu'à `lengthBonusMaxMultiplier` atteint à
        // `lengthBonusThreshold` caractères (progression linéaire, plafonnée).
        length_bonus_enabled: bool [default: false],
        length_bonus_threshold: int [default: 200],
        length_bonus_max_multiplier: float [default: 2.0],

        // Courbe d'XP : `curveBaseXp * niveau^curveExponent + curveLinearXp * niveau`.
        // Les valeurs par défaut reproduisent la courbe historique codée en dur, pour
        // que l'activation du réglage ne déplace aucun niveau existant.
        curve_base_xp: int [default: 100],
        curve_linear_xp: int [default: 200],
        curve_exponent: float [default: 2.0],
        // 0 = pas de plafond de niveau.
        max_level: int [default: 0],

        // Conditions d'attribution de l'XP vocale.
        voice_require_unmuted: bool [default: true],
        voice_require_undeafened: bool [default: true],
        voice_ignore_afk_channel: bool [default: true],
        // Nombre minimum d'humains connectés au salon pour que l'XP soit accordée.
        voice_min_members: int [default: 1],

        // Plafond d'XP gagnable par jour et par membre. 0 = illimité.
        daily_xp_cap: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "level_configs_guildId_fkey",
    },
}
