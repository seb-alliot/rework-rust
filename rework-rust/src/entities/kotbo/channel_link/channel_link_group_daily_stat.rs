use runique::prelude::*;

// Trafic d'un pont, par jour et par salon : messages partis de ce salon,
// copies arrivées dans ce salon, copies perdues en route. Des nombres seuls,
// aucun membre : `ChannelLinkGroupMessage` ne peut pas servir à compter, il
// reste vide quand le pont ne relaie ni éditions ni suppressions. Salon sans
// clé étrangère vers le membre : un salon retiré du pont garde son historique.
// Suit `Guild.analyticsEnabled` du serveur propriétaire.
model! {
    ChannelLinkGroupDailyStat,
    table: "channel_link_group_stats",
    pk: id => Pk,
    {
        group_id: Pk [required],
        // YYYY-MM-DD
        date_key: text [required],
        guild_id: text [required],
        channel_id: text [required],

        sent: int [default: 0],
        received: int [default: 0],
        failed: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: ChannelLinkGroup via group_id [cascade],
    },
    meta: {
        unique_together: [(group_id, date_key, guild_id, channel_id) as "channel_link_group_stats_key"],
    },
}
