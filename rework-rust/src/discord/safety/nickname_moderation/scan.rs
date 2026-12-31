//! All the names of a server, looked at in one go.
// Bot: nicknameModerationService.ts, `scanAndModeratePseudos`.
use runique::prelude::{
    serde_json::{self, Value},
    *,
};

use base_discord::{
    rights::{permissions::MANAGE_NICKNAMES, reach::BotReach},
    server_content::server,
};
use discord_shared::{checks::failures::Failed, module::Request};
use guild_core::language;

use crate::{
    replacing::{Place, SCAN},
    rules::Rules,
};

/// Between two nicknames given: Discord takes some ten of them in ten seconds.
const PAUSE: Duration = Duration::from_millis(200);

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scanned {
    #[serde(rename = "scannedCount")]
    pub looked_at: usize,
    renamed_count: usize,
    /// The bots, and who the bot can't rename.
    #[serde(rename = "skippedCount")]
    pub skipped: usize,
    #[serde(rename = "errorCount")]
    pub errors: usize,
    pub renamed: Vec<Renamed>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Renamed {
    pub user_id: String,
    pub original: String,
}

pub async fn asked(request: &Request) -> Result<Value, Failed> {
    let scanned = scan(&request.engine.db, &request.guild_id).await?;
    serde_json::to_value(scanned).map_err(|_| Failed::Undelivered("bilan des pseudos illisible"))
}

pub async fn scan(db: &ADb, guild_id: &str) -> Result<Scanned, Failed> {
    let mut scanned = Scanned::default();
    let reach = BotReach::on(guild_id).await?;
    if !reach.has(MANAGE_NICKNAMES) {
        tracing::warn!(
            guild_id,
            "le bot ne peut pas renommer, pseudos non examinés"
        );
        return Ok(scanned);
    }
    let server = server::server(guild_id).await?;
    let (Some(server), Some(rules)) = ((*server).as_ref(), Rules::of(db, guild_id).await?) else {
        return Ok(scanned);
    };
    let place = Place {
        db,
        guild_id,
        server,
        log_channel_id: rules.settings.log_channel_id.as_deref(),
        lang: language::spoken_on(db, guild_id).await,
    };
    let members = server::ask_members(guild_id).await?;
    for member in members.iter() {
        if member.user.bot || !reach.may_rename(member) {
            scanned.skipped += 1;
            continue;
        }
        scanned.looked_at += 1;
        if !rules.refuse(member) {
            continue;
        }
        let user_id = member.id();
        if let Err(error) = place.replace(member, &SCAN).await {
            scanned.errors += 1;
            tracing::warn!(%error, guild_id, user_id, "pseudo non remplacé");
            continue;
        }
        scanned.renamed.push(Renamed {
            user_id: user_id.to_string(),
            original: member.shown_name().to_string(),
        });
        tokio::time::sleep(PAUSE).await;
    }
    scanned.renamed_count = scanned.renamed.len();
    Ok(scanned)
}
