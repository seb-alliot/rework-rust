//! The message a node keeps up to date: posted the first time, written over then. One that
//! was removed, or whose channel was changed in the editor, is posted again.
// Bot: workflow/keptMessage.ts.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::content_in;
use crate::{
    effects::{Around, Refused},
    reading::found::{given, given_place},
};
use base_database::db::{create_or_change, now};
use base_discord::{
    DiscordError,
    requests::messages::{self, Message},
    server_content::server,
};
use discord_shared::turns::wait_for_turn;
use entities_automations::workflow_kept_message::{ActiveModel, Column, Entity};
use guild_workflows::{
    effects::{ActionCall, Outputs},
    values::{MessageValue, written},
};

pub(super) async fn keep(around: &Around<'_>, call: ActionCall<'_>) -> Result<Outputs, Refused> {
    let place = given_place(around, given(call.inputs, "channel")).await?;
    let text = content_in(call, "Tenir un message à jour")?;
    // A graph never saved has nothing to hold the message by.
    let message_id = if around.workflow_id.is_empty() {
        messages::post_or_why(&place.id, &Message::text(text.as_str())).await?
    } else {
        kept_up_to_date(around, call.node_id, &place.id, &text).await?
    };
    let message = MessageValue {
        id: message_id,
        content: text,
        channel_id: place.id,
        author_id: server::bot_id().await.unwrap_or_default(),
        attachment_count: Some(0),
    };
    Ok(Outputs::from_iter([(
        "message".to_string(),
        written(&message),
    )]))
}

/// Gives the identifier of the message, the one kept or a new one.
async fn kept_up_to_date(
    around: &Around<'_>,
    node_id: &str,
    channel_id: &str,
    text: &str,
) -> Result<String, Refused> {
    let db = &around.engine.db;
    let workflow_id = around.workflow_id;
    // Two runs at once would each post a first message, and forget one of them.
    let _turn = wait_for_turn(format!("workflow-kept:{workflow_id}:{node_id}")).await;

    let kept = search!(Entity => WorkflowId eq workflow_id, NodeId eq node_id)
        .first(db)
        .await?;
    if let Some(kept) = kept.filter(|kept| kept.channel_id == channel_id)
        && write_over(channel_id, &kept.message_id, json!({ "content": text })).await?
    {
        return Ok(kept.message_id);
    }
    let message_id = messages::post_or_why(channel_id, &Message::text(text)).await?;
    let row = ActiveModel {
        workflow_id: Set(workflow_id.to_string()),
        node_id: Set(node_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        message_id: Set(message_id.clone()),
        updated_at: Set(now()),
    };
    create_or_change(db, row, &[Column::WorkflowId, Column::NodeId]).await?;
    Ok(message_id)
}

/// Whether the message was still there.
async fn write_over(channel_id: &str, message_id: &str, text: Value) -> Result<bool, Refused> {
    match messages::edit_written(channel_id, message_id, text).await {
        Ok(()) => Ok(true),
        Err(refusal) if matches!(refusal.error, DiscordError::Refused(404)) => Ok(false),
        Err(refusal) => Err(refusal.into()),
    }
}
