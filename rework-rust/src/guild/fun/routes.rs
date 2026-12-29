//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}/fun`.
use runique::prelude::*;

use super::{confessions, emoji_riddles, read, restarts, settings_changes};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/fun" => get(read).patch(settings_changes::save_settings), name = "fun",
        "/api/dashboard/guilds/{guild_id}/fun/counting/reset" => post(restarts::counting), name = "fun_counting_restart",
        "/api/dashboard/guilds/{guild_id}/fun/guess-number/reset" => post(restarts::number_to_guess), name = "fun_guess_number_restart",
        "/api/dashboard/guilds/{guild_id}/fun/word-chain/reset" => post(restarts::word_chain), name = "fun_word_chain_restart",
        "/api/dashboard/guilds/{guild_id}/fun/emoji-riddle/reset" => post(restarts::emoji_riddle), name = "fun_emoji_riddle_restart",
        "/api/dashboard/guilds/{guild_id}/fun/confessions" => get(confessions::read), name = "fun_confessions",
        "/api/dashboard/guilds/{guild_id}/fun/emoji-riddles" => get(emoji_riddles::read).post(emoji_riddles::add), name = "fun_emoji_riddles",
        "/api/dashboard/guilds/{guild_id}/fun/emoji-riddles/{riddle_id}" => patch(emoji_riddles::change).delete(emoji_riddles::remove), name = "fun_emoji_riddle",
    }
}
