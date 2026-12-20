use runique::prelude::*;

// Photo unique de l'XP et du solde au début de la collecte, prise par la migration.
model! {
    WrappedBaseline,
    table: "wrapped_baselines",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        xp: int [nullable],
        balance: int [nullable],
        rpg_level: int [nullable],
        rpg_xp: int [nullable],
        taken_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [(user_id)],
    },
}
