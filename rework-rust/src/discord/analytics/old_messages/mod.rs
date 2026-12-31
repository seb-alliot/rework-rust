//! The messages kept from before the bot counted them: their content
//! (`contentStatsBackfillService.ts`), who answered whom
//! (`conversationStatsBackfillService.ts`), their words and their mentions
//! (`wordStatsBackfillService.ts`). Each is read once, a part at a time.
mod content;
mod conversations;
mod mentions;
mod servers;
mod status;
mod words;

use runique::{
    prelude::{serde_json::Value, *},
    tokio::sync::Mutex,
};

use self::status::Purpose;
use discord_shared::{checks::failures::Failed, module::Request};

/// One server at a time for each.
static CONTENT: Mutex<()> = Mutex::const_new(());
static CONVERSATIONS: Mutex<()> = Mutex::const_new(());
static WORDS: Mutex<()> = Mutex::const_new(());

/// Goes on with what is left to read. It may take hours: the task doesn't wait for it.
pub async fn go_on(engine: &AEngine) -> Result<(), Failed> {
    for (turn, purpose) in [
        (&CONTENT, Purpose::Content),
        (&CONVERSATIONS, Purpose::Conversations),
    ] {
        let Ok(turn) = turn.try_lock() else {
            continue;
        };
        let engine = engine.clone();
        tokio::spawn(async move {
            let _turn = turn;
            if let Err(error) = servers::read_everywhere(&engine, purpose).await {
                tracing::error!(%error, "lecture des anciens messages impossible");
            }
        });
    }
    if let Ok(turn) = WORDS.try_lock() {
        let engine = engine.clone();
        tokio::spawn(async move {
            let _turn = turn;
            if let Err(error) = words::go_on_everywhere(&engine).await {
                tracing::error!(%error, "indexation des mots impossible");
            }
        });
    }
    Ok(())
}

/// The server just asked for its words to be counted. Nobody waits for the end.
pub async fn on_words_turned_on(request: &Request) -> Result<Value, Failed> {
    let Request {
        engine, guild_id, ..
    } = request;
    // Now, and not when their turn comes: the messages after it are counted as they come.
    let is_to_read = words::prepare(engine, guild_id).await?;
    let (engine, guild_id) = (engine.clone(), guild_id.clone());
    tokio::spawn(async move {
        let _turn = WORDS.lock().await;
        if !is_to_read {
            fill_mentions(&engine, &guild_id).await;
        } else if let Err(error) = words::go_on(&engine, &guild_id).await {
            tracing::error!(%error, guild_id, "indexation des mots impossible");
        }
    });
    Ok(Value::Null)
}

/// The words are read even without the mentions.
async fn fill_mentions(engine: &AEngine, guild_id: &str) {
    match mentions::fill(&engine.db, guild_id).await {
        Ok(0) => {}
        Ok(filled) => tracing::info!(filled, guild_id, "mentions des anciens messages relevées"),
        Err(error) => {
            tracing::error!(%error, guild_id, "mentions des anciens messages non relevées");
        }
    }
}
