//! Hiding the channels from those who haven't accepted the rules yet.
use std::sync::{Mutex, PoisonError};

use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use base_discord::{
    DiscordError,
    requests::changes::{Target, create_role, show_channel},
    rights::permissions::VIEW_CHANNEL,
    server_content::server::{self, Channel},
};
use base_scheduling::background::run_in_background;
use entities_servers::guild;
use guild_core::{language, save};

/// The role given with the acceptance when the server chose none, by the key of
/// its name.
const VERIFIED: &str = "defaults.verified_role";

/// Why the channels change, in the journal of Discord.
const REASON: &str = "defaults.rules_lock_reason";

/// What the channel said of seeing it, before it was hidden: nothing else is
/// ever put back.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Before {
    channel_id: String,
    target_id: String,
    previous: Option<bool>,
}

/// What the lock depends on, as the server chose it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
pub struct Rules {
    id: String,
    regulation_verification_enabled: bool,
    regulation_lock_enabled: bool,
    regulation_role_id: Option<String>,
    regulation_channel_id: Option<String>,
}

impl Rules {
    /// `None` for a server the database doesn't know.
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

/// The settings of the lock, with what the channels were before it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct LockedServer {
    regulation_verification_enabled: bool,
    regulation_lock_enabled: bool,
    regulation_role_id: Option<String>,
    regulation_channel_id: Option<String>,
    regulation_lock_snapshot: Option<serde_json::Value>,
}

impl LockedServer {
    async fn read(db: &ADb, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}

/// Two changes on a server go one after the other.
static TURNS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(Mutex::default);

/// Puts the channels in line with the settings of the rules, which were those
/// of `before`. Discord limits its pace: the answer doesn't wait for it.
pub async fn follow(db: &ADb, before: &Rules) -> Result<(), DbErr> {
    let guild_id = before.id.as_str();
    let Some(mut after) = Rules::read(db, guild_id).await? else {
        return Ok(());
    };
    if after.regulation_verification_enabled && after.regulation_role_id.is_none() {
        match verified_role(db, guild_id).await {
            Ok(role) => {
                let changes = guild::ActiveModel {
                    regulation_role_id: Set(Some(role.clone())),
                    ..Default::default()
                };
                save(db, guild_id, changes).await?;
                after.regulation_role_id = Some(role);
            }
            Err(error) => {
                tracing::error!(%error, guild_id, "rôle du règlement impossible à créer");
            }
        }
    }

    let is_concerned = is_wanted(before) || is_wanted(&after);
    let has_changed = is_wanted(before) != is_wanted(&after)
        || before.regulation_role_id != after.regulation_role_id
        || before.regulation_channel_id != after.regulation_channel_id;
    if is_concerned && has_changed {
        let (db, guild_id) = (db.clone(), guild_id.to_string());
        run_in_background("verrouillage du règlement", async move {
            apply(&db, &guild_id).await
        });
    }
    Ok(())
}

fn is_wanted(rules: &Rules) -> bool {
    rules.regulation_verification_enabled && rules.regulation_lock_enabled
}

async fn verified_role(db: &ADb, guild_id: &str) -> Result<String, DiscordError> {
    let server = server::ask_server(guild_id).await?;
    // The language may have changed since it was made.
    let names = language::AVAILABLE.map(|language| Lang::from(language).get(VERIFIED));
    let known = server
        .iter()
        .flat_map(|server| &server.roles)
        .find(|role| names.contains(&role.name.as_str().into()));
    if let Some(role) = known {
        return Ok(role.id.clone());
    }
    let lang = language::spoken_on(db, guild_id).await;
    create_role(
        guild_id,
        &lang.get(VERIFIED),
        &lang.get("defaults.verified_role_reason"),
    )
    .await
}

/// Puts the channels back as they were, then hides them again if the settings
/// still ask for it: they are read once the turn has come.
async fn apply(db: &ADb, guild_id: &str) -> Result<()> {
    let turn = Arc::clone(
        TURNS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(guild_id.to_string())
            .or_default(),
    );
    let _turn = turn.lock().await;

    let Some(rules) = LockedServer::read(db, guild_id).await? else {
        return Ok(());
    };
    let bot_id = server::bot_id().await?;
    let hidden: Vec<Before> = rules
        .regulation_lock_snapshot
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    let lang = language::spoken_on(db, guild_id).await;
    let reason = lang.get(REASON);
    let mut kept = Vec::new();
    if !hidden.is_empty() {
        kept = restore_channels(guild_id, &bot_id, hidden, &reason).await?;
        remember(db, guild_id, &kept).await?;
    }
    if rules.regulation_verification_enabled
        && rules.regulation_lock_enabled
        && let Some(role_id) = &rules.regulation_role_id
        && let Some(rules_id) = &rules.regulation_channel_id
    {
        hide(db, guild_id, &bot_id, role_id, rules_id, kept, &reason).await?;
    }
    Ok(())
}

/// Gives back what couldn't be undone. The last change is undone first: the bot
/// keeps its own access until the end.
async fn restore_channels(
    guild_id: &str,
    bot_id: &str,
    hidden: Vec<Before>,
    reason: &str,
) -> Result<Vec<Before>, DiscordError> {
    // Without the bot on the server, nothing can be undone, nor forgotten.
    let Some(server) = server::ask_server(guild_id).await? else {
        return Ok(hidden);
    };
    let channels: HashMap<&str, &Channel> = server
        .channels
        .iter()
        .map(|channel| (channel.id.as_str(), channel))
        .collect();
    let mut kept = Vec::new();
    for entry in hidden.into_iter().rev() {
        // Deleted since.
        let Some(&channel) = channels.get(entry.channel_id.as_str()) else {
            continue;
        };
        let target = if entry.target_id == bot_id {
            Target::Member(bot_id)
        } else {
            Target::Role(&entry.target_id)
        };
        if let Err(error) = show_channel(channel, target, entry.previous, reason).await {
            tracing::warn!(%error, guild_id, channel = channel.name, "salon impossible à rétablir");
            kept.push(entry);
        }
    }
    kept.reverse();
    Ok(kept)
}

/// Leaves only the channel of the rules to those without the role.
async fn hide(
    db: &ADb,
    guild_id: &str,
    bot_id: &str,
    role_id: &str,
    rules_id: &str,
    mut kept: Vec<Before>,
    reason: &str,
) -> Result<()> {
    // Asked again: the channels have just been put back.
    let Some(server) = server::ask_server(guild_id).await? else {
        return Ok(());
    };
    if !server.roles.iter().any(|role| role.id == role_id) {
        tracing::error!(guild_id, role_id, "rôle du règlement introuvable");
        return Ok(());
    }

    // Discord gives the role of everybody the identifier of the server.
    let everyone = Target::Role(guild_id);
    let plan: Vec<(&Channel, Vec<(Target<'_>, bool)>)> = server
        .channels
        .iter()
        .filter(|channel| !channel.is_thread())
        .filter_map(|channel| {
            if channel.id == rules_id {
                return Some((channel, vec![(everyone, true)]));
            }
            // A channel already closed is private: the role would open it. The
            // others are opened to the bot and the role before being closed.
            server.is_open(channel).then(|| {
                let changes = vec![
                    (Target::Member(bot_id), true),
                    (Target::Role(role_id), true),
                    (everyone, false),
                ];
                (channel, changes)
            })
        })
        .collect();

    // Written down before the channels change: stopped halfway, it can still be
    // undone. What couldn't be put back keeps its first value.
    let mut known: HashSet<(&str, &str)> = kept
        .iter()
        .map(|entry| (entry.channel_id.as_str(), entry.target_id.as_str()))
        .collect();
    let mut added = Vec::new();
    for (channel, changes) in &plan {
        for (target, _) in changes {
            if known.insert((channel.id.as_str(), target.id())) {
                added.push(Before {
                    channel_id: channel.id.clone(),
                    target_id: target.id().to_string(),
                    previous: shown_to(channel, *target),
                });
            }
        }
    }
    kept.extend(added);
    remember(db, guild_id, &kept).await?;

    for (channel, changes) in plan {
        for (target, visible) in changes {
            if let Err(error) = show_channel(channel, target, Some(visible), reason).await {
                tracing::warn!(%error, guild_id, channel = channel.name, "salon impossible à masquer");
                // Closed without being opened to the role, nobody would see it.
                break;
            }
        }
    }
    Ok(())
}

/// What the channel says of `target` seeing it, if anything.
fn shown_to(channel: &Channel, target: Target<'_>) -> Option<bool> {
    let (allow, deny) = channel.rule_of(target.id());
    if allow & VIEW_CHANNEL != 0 {
        Some(true)
    } else if deny & VIEW_CHANNEL != 0 {
        Some(false)
    } else {
        None
    }
}

async fn remember(db: &ADb, guild_id: &str, hidden: &[Before]) -> Result<()> {
    let changes = guild::ActiveModel {
        regulation_lock_snapshot: Set(Some(serde_json::to_value(hidden)?)),
        ..Default::default()
    };
    save(db, guild_id, changes).await?;
    Ok(())
}
