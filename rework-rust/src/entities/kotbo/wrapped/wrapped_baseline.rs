use runique::prelude::*;

// Photo unique de l'XP et du solde au début de la collecte, prise par la migration.
model! {
    WrappedBaseline,
    table: "wrapped_baselines",
    columns: camelCase,
    pk: (guild_id, user_id),
    {
        guild_id: text [required],
        user_id: text [required],
        xp: int [nullable],
        balance: int [nullable],
        rpg_level: int [nullable],
        rpg_xp: int [nullable],
        taken_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wrapped_baselines_guildId_fkey",
    },
    meta: {
        indexes: [
            (user_id) as "wrapped_baselines_userId_idx",
        ],
    },
}
