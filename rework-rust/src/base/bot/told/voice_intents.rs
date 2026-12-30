//! Who moves or disconnects a member in voice: Discord doesn't tell it, and the
//! TypeScript bot writes it in the journal of the voice channels.
use runique::prelude::{Deserialize, Duration, Serialize, serde_json::json, tracing};

/// The member waits for it.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VoiceAct {
    Move,
    Disconnect,
}

/// Does `act` once the bot knows that `author` asks for it. The act is done
/// even when the bot doesn't answer; one that fails is taken back, or the next
/// move of the member would be said to be theirs.
pub async fn announced<T, E>(
    guild_id: &str,
    user_id: &str,
    kind: VoiceAct,
    author: &str,
    act: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    let id = announce(guild_id, user_id, kind, author).await;
    let done = act.await;
    if let (Err(_), Some(id)) = (&done, id) {
        take_back(&id).await;
    }
    done
}

/// Who a bot announced for this act, which is then taken off the list: `None` when no bot
/// is behind it.
pub async fn taken(guild_id: &str, user_id: &str, kind: VoiceAct) -> Option<String> {
    #[derive(Deserialize)]
    struct Taken {
        label: Option<String>,
    }

    let moved = json!({ "guildId": guild_id, "userId": user_id, "kind": kind });
    match super::ask::<Taken, _>("voice/take", &moved, LONGEST_WAIT).await {
        Ok(taken) => taken.label,
        Err(why) => {
            tracing::warn!(
                guild_id,
                user_id,
                why,
                "auteur annoncé d'un déplacement vocal non demandé"
            );
            None
        }
    }
}

async fn announce(guild_id: &str, user_id: &str, kind: VoiceAct, author: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Announced {
        id: String,
    }

    let intent = json!({ "guildId": guild_id, "userId": user_id, "kind": kind, "label": author });
    match super::ask::<Announced, _>("voice/announce", &intent, LONGEST_WAIT).await {
        Ok(announced) => Some(announced.id),
        Err(why) => {
            tracing::warn!(
                guild_id,
                user_id,
                why,
                "auteur d'un déplacement vocal non annoncé"
            );
            None
        }
    }
}

async fn take_back(id: &str) {
    let intent = json!({ "id": id });
    if let Err(why) = super::send_to_bot_and_wait("voice/take-back", &intent, LONGEST_WAIT).await {
        tracing::warn!(why, "annonce d'un déplacement vocal non retirée");
    }
}
