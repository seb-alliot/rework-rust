use runique::prelude::*;

// The score of a member at each game: words laid, games won, or times caught.
model! {
    FunGamePlayer,
    table: "fun_game_players",
    columns: camelCase,
    pk: (guild_id, user_id, game),
    {
        guild_id: text [required],
        user_id: text [required],
        game: text [required],
        score: int [default: 0],
        // Day of the last rewards, in the time of the server, and how many that day.
        rewarded_day: text [nullable],
        rewarded_today: int [default: 0],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "fun_game_players_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, game, score) as "fun_game_players_guildId_game_score_idx",
        ],
    },
}
