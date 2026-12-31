//! Kotbo Vision: the pictures of each message are compared with those the server refuses. A
//! copy is removed and its author sanctioned; one that is only close, the staff judges. It
//! also protects a server that never set anything.
// Bot: visionService.ts, `handleVision`.
pub mod decisions;
mod doubtful;
mod known;
pub mod newcomers;
mod punishment;
pub mod sources;
mod unseen;

use runique::prelude::{serde_json::Value, tracing};

use self::doubtful::Doubt;
use discord_automod::message_filters::posted::Posted;
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
};
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;
use guild_raid_protection::{
    content::vision::{
        handling::{
            matching::{self, How, Match},
            pictures::{Source, open_all},
        },
        known_pictures::catalogue,
    },
    settings,
};

/// Asked when the lists or the pictures of a server changed elsewhere.
pub const CATALOGUE_CHANGED: Requested = Requested {
    name: "vision_catalogue",
    run: |request| Box::pin(read_again(request)),
};

async fn read_again(request: &Request) -> Result<Value, Failed> {
    catalogue::forget(&request.engine.db, &request.guild_id).await;
    Ok(Value::Null)
}

/// Judges the pictures `shown` by the message, which isn't from the staff; `false` when it
/// stays, and the next filters judge it. `saved` is `None` for a server that never set
/// anything.
pub async fn refuse(posted: &Posted<'_>, saved: Option<&Settings>, shown: Vec<Source>) -> bool {
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let pictures = open_all(shown).await;
    let found = match matching::find(db, guild_id, &pictures).await {
        Ok(found) => found,
        Err(error) => {
            tracing::error!(%error, guild_id, "catalogue d'images hors d'atteinte");
            return false;
        }
    };
    let Some(found) = found else {
        return match saved {
            Some(settings) => unseen::refuse(posted, settings, &pictures).await,
            None => false,
        };
    };
    let first;
    let settings = if let Some(settings) = saved {
        settings
    } else {
        first = match settings::of_server(db, guild_id).await {
            Ok(settings) => settings,
            Err(error) => {
                tracing::error!(%error, guild_id, "réglages de la protection non créés");
                return false;
            }
        };
        &first
    };
    if found.likeness.is_certain {
        known::refuse(posted, settings, &found).await;
        return true;
    }
    ask_about(posted, settings, &found).await
}

/// Asks the staff about a picture close to a refused one.
async fn ask_about(posted: &Posted<'_>, settings: &Settings, found: &Match) -> bool {
    let lang = posted.lang().await;
    let suffix = if found.how == How::Inside {
        said(lang, "x9_vision_uncertain_summary_window", &[])
    } else {
        String::new()
    };
    let percent = found.percent();
    let values = [("percent", percent.as_str()), ("suffix", suffix.as_str())];
    let doubt = Doubt {
        picture: &found.picture,
        list: found.list.as_ref(),
        close_to: Some(found.entry_id()),
        score: found.likeness.similarity(),
        summary: said(lang, "x9_vision_uncertain_summary", &values),
        title: match &found.list {
            Some(list) => {
                let values = [("name", list.name.as_str())];
                said(lang, "x9_vision_uncertain_title_list", &values)
            }
            None => said(lang, "x9_vision_uncertain_title_probable", &[]),
        },
    };
    doubtful::ask(posted, settings, doubt, lang).await
}
