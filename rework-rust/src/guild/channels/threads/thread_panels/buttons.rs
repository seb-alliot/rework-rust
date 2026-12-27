//! The buttons of a panel and the questions they ask, changed while its row is
//! held: two members saving at once come one after the other, and neither loses
//! what the other did.
//!
//! The bot writes the journal, and the message of a published panel again, once the
//! panel is saved with them. Those of a draft are kept with it, and so are the new
//! ones of a saved panel, until each is saved.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};
use tokio::sync::OwnedMutexGuard;

use super::{
    check_aims, check_channels, refusal_message,
    sent_panel::{MOST_BUTTONS, Wrong, buttons_in, panel_in, questions_in},
};
use crate::threads::{
    thread_drafts::{self, HeldDraft, Making, is_draft},
    thread_rows,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::whole_row::whole_row;
use base_discord::server_content::server::{self, Server};
use base_web::response::Failure;
use entities_channels::thread_panel::{ActiveModel, Column, Entity, Model};
use guild_core::access::InGuild;

/// A panel nobody else changes until it is saved. Dropped, it is let go as it was.
pub enum HeldPanel {
    Saved {
        transaction: DatabaseTransaction,
        panel: Box<Model>,
        server: Arc<Option<Server>>,
        /// The bot doesn't save it meanwhile.
        turn: OwnedMutexGuard<()>,
    },
    Draft {
        held: HeldDraft,
        server: Arc<Option<Server>>,
    },
    /// A new button of a saved one, alone.
    New(HeldDraft),
}

/// `buttons` as a panel keeps them, with their ids.
pub fn checked(buttons: &[Value]) -> Result<Vec<Value>, Failure> {
    let (buttons, _) = buttons_in(buttons).map_err(refusal_message)?;
    Ok(buttons)
}

/// Refuses one more button to a panel that has `count` of them.
pub fn check_room(count: usize) -> Result<(), Failure> {
    if count < MOST_BUTTONS {
        Ok(())
    } else {
        Err(refusal_message(Wrong::TooManyButtons))
    }
}

/// Whether the buttons of the saved panel `id` aren't those it was last saved with.
pub async fn have_changed(engine: &AEngine, member: &InGuild, id: &str) -> Result<bool, Failure> {
    let guild_id = member.guild_id.as_str();
    let Some(saved) = thread_rows::last_saved(engine, guild_id, id).await? else {
        return Ok(false);
    };
    let buttons: Option<Value> = Entity::find_by_id(id)
        .select_only()
        .column(Column::Buttons)
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple()
        .one(&engine.db)
        .await?;
    Ok(buttons.is_some_and(|buttons| buttons != Value::Array(saved)))
}

/// Holds the new button `key` of the saved panel `id`, which isn't in it yet.
pub async fn hold_new(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    key: &str,
) -> Result<HeldPanel, Failure> {
    let held = thread_drafts::hold_new_button(engine, member, id, key).await?;
    Ok(HeldPanel::New(held))
}

/// Holds the panel `id` of the member's server, or their draft of one.
pub async fn hold_panel(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
) -> Result<HeldPanel, Failure> {
    // Asked first: nobody waits for Discord behind a row that is held.
    let server = server::server(&member.guild_id).await?;
    if is_draft(id) {
        let held = thread_drafts::hold_draft(engine, member, Making::Panel, id).await?;
        return Ok(HeldPanel::Draft { held, server });
    }
    let turn = thread_rows::wait_for_turn(&member.guild_id, id).await;
    let transaction = engine.db.begin().await?;
    let panel = Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .lock_exclusive()
        .one(&transaction)
        .await?
        .ok_or_else(|| {
            let why = t("api.thread_panel_not_found");
            Failure::refused(StatusCode::NOT_FOUND, &why)
        })?;
    Ok(HeldPanel::Saved {
        transaction,
        panel: Box::new(panel),
        server,
        turn,
    })
}

impl HeldPanel {
    pub fn buttons(&self) -> Vec<Value> {
        match self {
            Self::Saved { panel, .. } => buttons_of(&panel.buttons),
            Self::Draft { held, .. } | Self::New(held) => held.draft.rows.clone(),
        }
    }

    /// Gives the buttons as they are then kept: a new one, or a new question, has its
    /// id there. The journal and the message wait for the panel to be saved.
    pub async fn save(
        self,
        engine: &AEngine,
        member: &InGuild,
        buttons: Vec<Value>,
    ) -> Result<Vec<Value>, Failure> {
        let (transaction, panel, server, _turn) = match self {
            Self::Saved {
                transaction,
                panel,
                server,
                turn,
            } => (transaction, panel, server, turn),
            Self::Draft { held, server } => {
                let (buttons, aims) = buttons_in(&buttons).map_err(refusal_message)?;
                // The channel of the panel is checked once all of it is saved.
                check_aims((*server).as_ref(), None, &aims)?;
                return save_draft(held, buttons).await;
            }
            // Removed.
            Self::New(held) if buttons.is_empty() => {
                held.forget().await?;
                return Ok(buttons);
            }
            Self::New(held) => {
                let mut buttons = buttons;
                for button in &mut buttons {
                    // The rest is checked once it is in its panel.
                    button["fields"] = questions_in(button).map_err(refusal_message)?.into();
                }
                return save_draft(held, buttons).await;
            }
        };
        // The bot checks the whole panel, whatever changes in it.
        let mut whole = whole_row(&*panel);
        whole["buttons"] = buttons.into();
        let checked = panel_in(&whole).map_err(refusal_message)?;
        check_channels((*server).as_ref(), &panel.channel_id, &checked)?;

        let before = buttons_of(&panel.buttons);
        let buttons = buttons_of(&checked.buttons);
        if buttons == before {
            return Ok(buttons);
        }
        thread_rows::keep_saved(engine, &member.guild_id, &panel.id, &before).await?;
        let changes = ActiveModel {
            id: Set(panel.id),
            buttons: Set(checked.buttons),
            ..Default::default()
        };
        changes.update(&transaction).await?;
        transaction.commit().await?;

        forget_server_at_once(engine, &member.guild_id).await;
        Ok(buttons)
    }
}

fn buttons_of(list: &Value) -> Vec<Value> {
    list.as_array().cloned().unwrap_or_default()
}

async fn save_draft(mut held: HeldDraft, buttons: Vec<Value>) -> Result<Vec<Value>, Failure> {
    held.draft.rows = buttons;
    held.save().await.map(|draft| draft.rows)
}
