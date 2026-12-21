use runique::prelude::*;

model! {
    MemberLevel,
    table: "member_levels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        xp: int [default: 0],
        level: int [default: 0],
        last_xp_gain: timestamp [auto_now],

        // Compteur du plafond `LevelConfig.dailyXpCap`, porté par la ligne du membre
        // plutôt que par une table dédiée : la cardinalité est la même et cette ligne
        // est déjà écrite à chaque gain, ce qui évite un second enregistrement à
        // purger. `dailyXpDate` est le jour UTC (YYYY-MM-DD) auquel `dailyXp` se
        // rapporte ; un jour différent vaut compteur remis à zéro.
        daily_xp: int [default: 0],
        daily_xp_date: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "member_levels_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "member_levels_guildId_userId_key",
        ],
        indexes: [
            (guild_id, xp) as "member_levels_guildId_xp_idx",
            (user_id) as "member_levels_userId_idx",
        ],
    },
}
