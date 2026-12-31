//! What the members of the line are told, in the channel of the captcha.
use runique::prelude::Duration;

use super::{TO_ASK_AGAIN, TO_ENTER, line};
use crate::captcha::{Captcha, say_for};
use base_discord::requests::messages::{Mentions, Message};
use guild_moderation::bot_texts::said;

pub async fn call_in(captcha: &Captcha<'_>, voice_channel_id: &str, user_id: &str) {
    let lang = captcha.lang;
    let values = [
        ("member", &*format!("<@{user_id}>")),
        ("channel", voice_channel_id),
        ("seconds", &TO_ENTER.as_secs().to_string()),
    ];
    let mut notice = said(lang, "x9_vcaptcha_turn_notice", &values);
    // Staying to hear it again is only for who has nobody behind them.
    notice += &if line::length(captcha.guild_id()) > 1 {
        said(lang, "x9_vcaptcha_turn_replay_queue", &[])
    } else {
        let seconds = TO_ASK_AGAIN.as_secs().to_string();
        said(
            lang,
            "x9_vcaptcha_turn_replay_stay",
            &[("seconds", &seconds)],
        )
    };
    tell(captcha, user_id, notice, TO_ENTER + Duration::from_secs(30)).await;
}

pub async fn tell_missed(captcha: &Captcha<'_>, user_id: &str) {
    let member = format!("<@{user_id}>");
    let values = [("member", member.as_str())];
    let notice = said(captcha.lang, "x9_vcaptcha_missed_turn", &values);
    tell(captcha, user_id, notice, Duration::from_secs(60)).await;
}

async fn tell(captcha: &Captcha<'_>, user_id: &str, notice: String, stays: Duration) {
    if let Some(channel_id) = captcha.channel_id() {
        let notice = Message::text(notice).notifying(Mentions::of_member(user_id));
        say_for(channel_id, notice, stays).await;
    }
}
