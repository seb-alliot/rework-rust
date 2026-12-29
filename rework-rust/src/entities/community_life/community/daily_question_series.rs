use runique::prelude::*;

// A question published at a fixed interval; the answers stay private until revealed.
model! {
    DailyQuestionSeries,
    table: "daily_question_series",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        channel_id: text [required],
        enabled: bool [default: true],
        interval_hours: int [default: 24],
        reveal_after_hours: int [default: 23],
        reward_coins: int [default: 0],
        reward_xp: int [default: 0],
        reward_clan_points: int [default: 0],
        allow_member_submissions: bool [default: false],
        next_run_at: timestamp [required],

        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "daily_question_series_guildId_fkey",
        has_many: DailyQuestion via series_id as questions,
    },
    meta: {
        indexes: [
            (guild_id) as "daily_question_series_guildId_idx",
            (enabled, next_run_at) as "daily_question_series_enabled_nextRunAt_idx",
        ],
    },
}
