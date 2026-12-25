//! Hiding the channels from those who haven't accepted the rules yet.
use std::sync::{Mutex, PoisonError};

use runique::{prelude::*, utils::aliases::ADb};

use base::{
    common::scheduling::background::run_in_background,
    discord::{
        DiscordError,
        requests::changes::{Target, create_role, show_channel},
        rights::permissions::VIEW_CHANNEL,
        server_content::server::{self, Channel},
    },
};
use entities_servers::guild;
use guild_core::save;

/// The role given with the acceptance when the server chose none.
const VERIFIED: &str = "Vérifié";

const REASON: &str = "Verrouillage du règlement";

/// What the channel said of seeing it, before it was hidden: nothing else is
/// ever put back.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Before {
    channel_id: String,
    target_id: String,
    previous: Option<bool>,
}

/// Two changes on a server go one after the other.
static TURNS: LazyLock<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(Mutex::default);

/// Puts the channels in line with the settings of the rules, which were those
/// of `before`. Discord limits its pace: the answer doesn't wait for it.
pub async fn follow(db: &ADb, before: &guild::Model) -> Result<(), DbErr> {
    let guild_id = before.id.as_str();
    let Some(mut after) = search!(guild::Entity => Id eq guild_id).first(db).await? else {
        return Ok(());
    };
    if after.regulation_verification_enabled && after.regulation_role_id.is_none() {
        match verified_role(guild_id).await {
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

fn is_wanted(guild: &guild::Model) -> bool {
    guild.regulation_verification_enabled && guild.regulation_lock_enabled
}

async fn verified_role(guild_id: &str) -> Result<String, DiscordError> {
    let server = server::ask_server(guild_id).await?;
    let known = server
        .iter()
        .flat_map(|server| &server.roles)
        .find(|role| role.name == VERIFIED);
    if let Some(role) = known {
        return Ok(role.id.clone());
    }
    create_role(
        guild_id,
        VERIFIED,
        "Créé automatiquement pour le règlement du serveur.",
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

    let Some(guild) = search!(guild::Entity => Id eq guild_id).first(db).await? else {
        return Ok(());
    };
    let bot_id = server::bot_id().await?;
    let hidden: Vec<Before> = guild
        .regulation_lock_snapshot
        .clone()
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    let mut kept = Vec::new();
    if !hidden.is_empty() {
        kept = restore_channels(guild_id, &bot_id, hidden).await?;
        remember(db, guild_id, &kept).await?;
    }
    if is_wanted(&guild)
        && let Some(role_id) = &guild.regulation_role_id
        && let Some(rules_id) = &guild.regulation_channel_id
    {
        hide(db, guild_id, &bot_id, role_id, rules_id, kept).await?;
    }
    Ok(())
}

/// Gives back what couldn't be undone. The last change is undone first: the bot
/// keeps its own access until the end.
async fn restore_channels(
    guild_id: &str,
    bot_id: &str,
    hidden: Vec<Before>,
) -> Result<Vec<Before>, DiscordError> {
    // Without the bot on the server, nothing can be undone, nor forgotten.
    let Some(server) = server::ask_server(guild_id).await? else {
        return Ok(hidden);
    };
    let mut kept = Vec::new();
    for entry in hidden.into_iter().rev() {
        // Deleted since.
        let Some(channel) = server.channels.iter().find(|c| c.id == entry.channel_id) else {
            continue;
        };
        let target = if entry.target_id == bot_id {
            Target::Member(bot_id)
        } else {
            Target::Role(&entry.target_id)
        };
        if let Err(error) = show_channel(channel, target, entry.previous, REASON).await {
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
    for (channel, changes) in &plan {
        for (target, _) in changes {
            let known =
                |entry: &Before| entry.channel_id == channel.id && entry.target_id == target.id();
            if !kept.iter().any(known) {
                kept.push(Before {
                    channel_id: channel.id.clone(),
                    target_id: target.id().to_string(),
                    previous: shown_to(channel, *target),
                });
            }
        }
    }
    remember(db, guild_id, &kept).await?;

    for (channel, changes) in plan {
        for (target, visible) in changes {
            if let Err(error) = show_channel(channel, target, Some(visible), REASON).await {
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
