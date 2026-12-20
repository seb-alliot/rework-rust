use runique::prelude::*;

// Temps de réponse par salon : un « tour » est la prise de parole d'un membre ;
// il est répondu quand un autre membre écrit dans le salon dans les 6 h. Les
// délais sont rangés par tranches pour estimer la médiane sans les stocker.
model! {
    ChannelResponseDailyStat,
    table: "channel_response_daily_stats",
    pk: id => Pk,
    {
        guild_id: text [required],
        // jour du tour
        date_key: text [required],
        channel_id: text [required],

        answered: int [default: 0],
        unanswered: int [default: 0],
        delay_sum_sec: int [default: 0],
        under1m: int [default: 0],
        under5m: int [default: 0],
        under15m: int [default: 0],
        under1h: int [default: 0],
        under6h: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, date_key, channel_id)],
    },
}
