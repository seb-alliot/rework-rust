//! What the bot keeps for itself in a channel. It has no rule of its own there: hiding or
//! closing it to `@everyone` would leave it outside too.
use base_discord::{
    requests::changes::Target,
    rights::permissions::{CONNECT, MANAGE_CHANNELS, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::channel_rules::RuleChange,
};
use guild_temp_voice::rights::change_to;

use super::{OnDiscord, held::held};
use crate::around::Around;

/// Before the channel is hidden: what the bot holds in the category, never more, as Discord
/// only lets it give what it has. Not what it holds in the channel, which may be locked.
pub async fn keep_bot_in(around: &Around, channel: &mut OnDiscord) {
    if around.is_admin(around.bot()) {
        return;
    }
    let category = channel.category.as_ref();
    let rules = category.map_or(&[][..], |category| category.rules.as_slice());
    let held = held(around.server(), around.bot(), rules);
    let (own, _) = channel.rules.of(&around.bot_id);
    let allow = (VIEW_CHANNEL | CONNECT | MANAGE_CHANNELS) & held & !own;
    if allow != 0 {
        let change = RuleChange {
            allow,
            ..RuleChange::default()
        };
        let bot = Target::Member(&around.bot_id);
        channel.try_to_write(bot, change).await;
    }
}

/// After the chat was closed to `@everyone`: the panel is posted there.
pub async fn let_bot_write(around: &Around, channel: &mut OnDiscord) {
    let held = held(around.server(), around.bot(), &channel.rules.rules);
    if held & SEND_MESSAGES == 0 {
        let bot = Target::Member(&around.bot_id);
        let change = change_to(SEND_MESSAGES, Some(true));
        channel.try_to_write(bot, change).await;
    }
}
