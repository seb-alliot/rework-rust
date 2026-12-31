//! Whether what happened is what a trigger listens to. An event that doesn't say what a
//! filter looks for doesn't pass it.
// Bot: workflow/{channelFilter,roleFilter,reactionFilter,buttonFilter,thresholdFilter}.ts.
use runique::prelude::{ADb, DbErr, serde_json::Value};

use base_discord::server_content::server::{Channel, Server};
use entities_automations::workflow;
use guild_workflows::{
    graph::{
        Graph,
        catalog::LONGEST_COOLDOWN_SECONDS,
        filters::{
            buttons_of, channels_of, emoji_name, emojis_of, messages_of, roles_of, threshold_of,
        },
    },
    kept::cooldowns,
};

pub fn is_for(server: &Server, graph: &Graph, payload: &Value) -> bool {
    is_in_channels(server, &channels_of(graph), payload)
        && is_among(&roles_of(graph), payload["roleId"].as_str())
        && is_among(&messages_of(graph), payload["messageId"].as_str())
        && is_among(
            &emojis_of(graph),
            payload["emoji"].as_str().map(emoji_name).as_deref(),
        )
        && is_among(&buttons_of(graph), payload["buttonKey"].as_str())
        && passes_threshold(graph, payload)
}

fn is_among(wanted: &[String], found: Option<&str>) -> bool {
    wanted.is_empty() || found.is_some_and(|found| wanted.iter().any(|one| one == found))
}

/// A channel counts with its threads, a category with its channels and theirs.
fn is_in_channels(server: &Server, wanted: &[String], payload: &Value) -> bool {
    const MOST_PLACES: usize = 3;

    if wanted.is_empty() {
        return true;
    }
    let first = payload["channelId"].as_str();
    let mut places =
        std::iter::successors(first, |id| server.channel(id).and_then(Channel::parent_id))
            .take(MOST_PLACES);
    places.any(|id| wanted.iter().any(|one| one == id))
}

/// The number has to fall after what there was, and up to what there is: a total that grows
/// by several at once passes it only once.
fn passes_threshold(graph: &Graph, payload: &Value) -> bool {
    let Some(threshold) = threshold_of(graph) else {
        return true;
    };
    let total = payload["before"].as_f64().zip(payload["after"].as_f64());
    total.is_some_and(|(before, after)| before < threshold && threshold <= after)
}

/// Whether the reactions of a message pass this number for the first time.
// Bot: a reaction taken off and put back passed it again, and started the automation as many
// times as the member wished.
pub async fn is_first_time(
    db: &ADb,
    workflow: &workflow::Model,
    graph: &Graph,
    payload: &Value,
) -> Result<bool, DbErr> {
    if workflow.trigger_type != "OnReactionMilestone" {
        return Ok(true);
    }
    let Some((trigger, threshold)) = graph.trigger().zip(threshold_of(graph)) else {
        return Ok(true);
    };
    let message_id = payload["messageId"].as_str().unwrap_or_default();
    let emoji = emoji_name(payload["emoji"].as_str().unwrap_or_default());
    let subject = format!("milestone:{threshold}:{message_id}:{emoji}");
    cooldowns::claim(
        db,
        &workflow.id,
        &trigger.id,
        &subject,
        LONGEST_COOLDOWN_SECONDS,
    )
    .await
}
