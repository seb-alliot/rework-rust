//! `/sanction list`: the sanctions of a member, five at a time. Its buttons work for two
//! minutes, for who asked.
pub mod shown;

use std::sync::{Mutex, MutexGuard};

use runique::{
    prelude::{ADb, Duration, HashMap, LazyLock, tokio, tracing},
    translation::Lang,
};

use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use discord_shared::{
    checks::failures::Failed,
    screens::{embeds, member_case::case_button},
    sending::calls::{CommandCall, ComponentCall, InteractionAddress},
};
use guild_moderation::{applied_sanctions::Person, bot_texts::said};

use self::shown::Page;
use base_locks::LockAnyway;

pub const PAGES: &str = "sanction:list:";
const PREVIOUS: &str = "sanction:list:prev";
const NEXT: &str = "sanction:list:next";
const PUBLISH: &str = "sanction:list:public";

const ANSWERS_FOR: Duration = Duration::from_secs(2 * 60);

/// A history whose buttons still work.
#[derive(Clone)]
struct Opened {
    guild_id: String,
    target: Person,
    /// Who asked for it.
    asker_id: String,
    page: u64,
    is_public: bool,
    lang: Lang,
    address: InteractionAddress,
}

/// By message. Restarted, the bot forgets them, as the TypeScript one.
static OPENED: LazyLock<Mutex<HashMap<String, Opened>>> = LazyLock::new(Mutex::default);

fn opened() -> MutexGuard<'static, HashMap<String, Opened>> {
    OPENED.lock_anyway()
}

fn opened_as(message_id: &str) -> Option<Opened> {
    opened().get(message_id).cloned()
}

pub async fn show(
    call: &CommandCall,
    guild_id: &str,
    target: Person,
    is_public: bool,
) -> Result<(), Failed> {
    let db = &call.engine.db;
    let history = Opened {
        guild_id: guild_id.to_string(),
        target,
        asker_id: call.user_id.clone(),
        page: 0,
        is_public,
        lang: call.lang,
        address: call.address().clone(),
    };
    let page = history.read(db).await?;
    let message = history.message(page, true).await;
    let message_id = call.edit_answer_and_locate(&message).await?;
    opened().insert(message_id.clone(), history);
    tokio::spawn(close_later(db.clone(), message_id));
    Ok(())
}

pub async fn use_button(call: &ComponentCall) -> Result<(), Failed> {
    let message_id = call.message.as_ref().map(|message| message.id.to_string());
    let found = message_id.and_then(|id| Some((opened_as(&id)?, id)));
    let Some((mut history, message_id)) = found else {
        return Ok(());
    };
    if history.asker_id != call.user_id {
        let title = said(history.lang, "b1_action_refused", &[]);
        let why = said(history.lang, "b1_only_moderator_paging", &[]);
        let embed = embeds::info(history.lang, &title, why).await;
        return call.answer_privately(&Message::embed(embed)).await;
    }
    let db = &call.engine.db;
    match call.custom_id.as_str() {
        PUBLISH => {
            let page = history.read(db).await?;
            return call.answer(&Message::embed(page.embed)).await;
        }
        PREVIOUS => history.page = history.page.saturating_sub(1),
        NEXT => history.page += 1,
        _ => return Ok(()),
    }
    let page = history.read(db).await?;
    history.page = page.number;
    let message = history.message(page, true).await;
    if let Some(kept) = opened().get_mut(&message_id) {
        kept.page = history.page;
    }
    call.update(message).await
}

/// The buttons stay, but no longer answer.
async fn close_later(db: ADb, message_id: String) {
    tokio::time::sleep(ANSWERS_FOR).await;
    let Some(history) = opened().remove(&message_id) else {
        return;
    };
    let closed = async {
        let page = history.read(&db).await?;
        let message = history.message(page, false).await;
        history.address.edit_answer(&message).await?;
        Ok::<_, Failed>(())
    };
    // The message may be gone.
    if let Err(error) = closed.await {
        tracing::debug!(%error, "historique de sanctions non refermé");
    }
}

impl Opened {
    /// The page asked for, or the last one when there are fewer.
    async fn read(&self, db: &ADb) -> Result<Page, Failed> {
        let page = Page::read(db, &self.guild_id, &self.target, self.page, self.lang).await?;
        Ok(page)
    }

    async fn message(&self, page: Page, is_open: bool) -> Message {
        let button = |style: Style, id: &str, label: &str| {
            Button::new(style, id, said(self.lang, label, &[]))
        };
        let mut buttons = vec![
            button(Style::Secondary, PREVIOUS, "b1_previous").disabled(!is_open || page.is_first()),
            button(Style::Secondary, NEXT, "b1_next").disabled(!is_open || page.is_last()),
        ];
        if is_open && !self.is_public {
            buttons.push(button(Style::Primary, PUBLISH, "b1_make_public"));
        }
        let case = case_button(&self.target.id, self.lang).await;
        Message::embed(page.embed).with_components(vec![
            Component::buttons(buttons),
            Component::buttons(vec![case]),
        ])
    }
}
