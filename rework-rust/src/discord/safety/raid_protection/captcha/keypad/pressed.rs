//! A key pressed. Only the member the keypad was posted for can play it.
// Bot: captchaService.ts, `handleKeypadButton`.
use runique::prelude::*;

use super::{read, shown, typed_with};
use crate::{
    captcha::{
        Captcha,
        outcome::{self, Mistake},
        sessions,
    },
    settings,
};
use base_database::db::now;
use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_protection::captcha_session::{ActiveModel, Entity, Model as Session};
use guild_moderation::bot_texts::said;

const STALE: &str = "captcha_kp_stale";
/// Another key was being dealt with.
const BUSY: &str = "captcha_kp_busy";

pub async fn press(call: &ComponentCall) -> Result<(), Failed> {
    let db = &call.engine.db;
    let Some((guild_id, (session_id, key))) = call.guild_id.as_deref().zip(read(&call.custom_id))
    else {
        return refuse(call, STALE).await;
    };
    let session: Option<Session> = search!(Entity => Id eq session_id, GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(session) = session else {
        return refuse(call, STALE).await;
    };
    if session.user_id != call.user_id {
        return refuse(call, "captcha_kp_not_yours").await;
    }
    let is_open = session.status == sessions::PENDING
        && session.mode == sessions::KEYPAD
        && session.expires_at > now();
    let settings = settings::read(db, guild_id).await?.filter(|_| is_open);
    let (Some(settings), Some(typed)) = (settings, typed_with(&session, key)) else {
        return refuse(call, STALE).await;
    };
    let captcha = Captcha::of(&call.engine, &settings).await;
    if typed.len() < session.code.len() {
        let changes = ActiveModel {
            input: Set(typed.clone()),
            ..<ActiveModel as Default>::default()
        };
        if !sessions::change(db, &session, changes).await? {
            return refuse(call, BUSY).await;
        }
        let session = Session {
            input: typed,
            ..session
        };
        return call.update(shown(&captcha, &session, None)).await;
    }
    if typed == session.code {
        accept(&captcha, call, &session).await
    } else {
        count_mistake(&captcha, call, session).await
    }
}

async fn accept(
    captcha: &Captcha<'_>,
    call: &ComponentCall,
    session: &Session,
) -> Result<(), Failed> {
    if !sessions::close(captcha.db(), session, sessions::VERIFIED).await? {
        return refuse(call, BUSY).await;
    }
    // Their roles come even when nothing can be answered them.
    let told = call.answer_later_privately().await;
    let is_let_in = outcome::passed(captcha, session, call.described_member().as_ref()).await;
    told?;
    let key = if is_let_in {
        "captcha_kp_success"
    } else {
        "captcha_kp_success_norole"
    };
    let answer = Message::text(said(call.lang, key, &[]));
    call.edit_answer(&answer).await
}

async fn count_mistake(
    captcha: &Captcha<'_>,
    call: &ComponentCall,
    session: Session,
) -> Result<(), Failed> {
    match outcome::count_mistake(captcha, session).await? {
        Mistake::Overtaken => refuse(call, BUSY).await,
        Mistake::Last(session) => {
            let told = call.update_later().await;
            outcome::failed(captcha, &session).await;
            told
        }
        Mistake::Left(session, left) => {
            let left = left.to_string();
            let why = said(call.lang, "captcha_kp_wrong", &[("left", &left)]);
            call.update(shown(captcha, &session, Some(&why))).await
        }
    }
}

async fn refuse(call: &ComponentCall, key: &str) -> Result<(), Failed> {
    let why = Message::text(said(call.lang, key, &[]));
    call.answer_privately(&why).await
}
