use runique::prelude::*;

model! {
    ClanPointDebt,
    table: "clan_point_debts",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // Toujours positif. La ligne est supprimée dès qu'elle retombe à zéro.
        amount: int [required],
        // Origine de la dette, pour l'affichage : 'BET' aujourd'hui.
        source: text [default: "BET"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "clan_point_debts_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "clan_point_debts_guildId_userId_key",
        ],
        indexes: [
            (guild_id, amount) as "clan_point_debts_guildId_amount_idx",
        ],
    },
}
