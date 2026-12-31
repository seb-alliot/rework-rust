//! The XP and the coins of a minute in voice: looked at every minute, as the TypeScript
//! bot does.
use runique::{prelude::*, tokio::task::JoinSet};

use super::{activity_coins, give_xp, places, settings::GainSettings};
use crate::{LEVELING, boosts::Boosts};
use base_discord::{DiscordError, requests::recent::Recent, server_content::server};
use discord_shared::{
    checks::failures::Failed,
    server::{server_settings::ServerSettings, servers},
    voices::{afk_channel, voice, voice_silence},
};
use guild_prestige::earned_points::Activity;

/// The members given their XP, or asked of Discord, at the same time.
const MOST_AT_ONCE: usize = 25;
/// Everyone in voice is looked at every minute: a change of their roles is followed after
/// this long at most.
const FRESH_FOR: Duration = Duration::from_secs(300);

const MOST_PRESENT: usize = 20_000;

/// Those in voice, by server and by member; `None` for a bot and for who left.
static PRESENT: LazyLock<Recent<Option<Present>>> =
    LazyLock::new(|| Recent::new(FRESH_FOR, FRESH_FOR).keeping_at_most(MOST_PRESENT));

pub async fn count_everywhere(engine: &AEngine) -> Result<(), Failed> {
    for (guild_id, places) in voice::kept(servers::is_served_here) {
        if places.is_empty() || !voice::is_known(&guild_id) {
            continue;
        }
        if let Err(error) = count_in(engine, &guild_id, &places).await {
            tracing::error!(%error, guild_id, "XP du vocal non donnée");
        }
    }
    Ok(())
}

/// What all the members of a server have in common.
struct Server {
    engine: AEngine,
    guild_id: String,
    gains: GainSettings,
    settings: Option<ServerSettings>,
    boosts: Boosts,
}

/// Someone in voice, who isn't a bot.
#[derive(Clone)]
struct Present {
    user_id: String,
    role_ids: Vec<String>,
}

/// `places` is the channel of each member in voice.
async fn count_in(
    engine: &AEngine,
    guild_id: &str,
    places: &HashMap<String, String>,
) -> Result<(), DbErr> {
    if !servers::runs(engine, guild_id, LEVELING).await? {
        return Ok(());
    }
    let gains = GainSettings::read(engine, guild_id).await?;
    let Some(gains) = gains.filter(|gains| gains.vocal_xp_per_min > 0) else {
        return Ok(());
    };
    let afk_id = if gains.voice_ignore_afk_channel {
        match afk_channel::of(guild_id).await {
            Ok(afk_id) => afk_id,
            // Said in the journal: nobody there is paid for being away.
            Err(_) => return Ok(()),
        }
    } else {
        None
    };
    let mut channels: HashMap<&str, Vec<&str>> = HashMap::new();
    for (user_id, channel_id) in places {
        channels.entry(channel_id).or_default().push(user_id);
    }
    channels.retain(|channel_id, _| {
        !gains.ignores_channel(channel_id) && afk_id.as_deref() != Some(*channel_id)
    });

    let fewest = usize::try_from(gains.voice_min_members).unwrap_or(0).max(1);
    let server = Arc::new(Server {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        gains,
        settings: ServerSettings::read(engine, guild_id).await?,
        boosts: Boosts::read_or_none(engine, guild_id).await,
    });
    let mut under_way = JoinSet::new();
    for (channel_id, user_ids) in channels {
        let present = humans(guild_id, &user_ids).await;
        // Humans only: with a music bot, a member alone would else make a conversation.
        if present.len() < fewest {
            continue;
        }
        for member in present {
            if under_way.len() >= MOST_AT_ONCE {
                under_way.join_next().await;
            }
            let (server, channel_id) = (server.clone(), channel_id.to_string());
            under_way.spawn(async move { server.pay(&member, &channel_id).await });
        }
    }
    while under_way.join_next().await.is_some() {}
    Ok(())
}

/// Who, among `user_ids`, is a member and not a bot. Someone Discord doesn't tell of waits
/// for the next minute.
async fn humans(guild_id: &str, user_ids: &[&str]) -> Vec<Present> {
    let mut present = Vec::with_capacity(user_ids.len());
    let mut asked = JoinSet::new();
    for user_id in user_ids {
        if asked.len() >= MOST_AT_ONCE {
            present.extend(asked.join_next().await.and_then(Result::ok).flatten());
        }
        asked.spawn(human(guild_id.to_string(), (*user_id).to_string()));
    }
    while let Some(found) = asked.join_next().await {
        present.extend(found.ok().flatten());
    }
    present
}

async fn human(guild_id: String, user_id: String) -> Option<Present> {
    let described = async {
        let member = server::member(&guild_id, &user_id).await?;
        let member = (*member).as_ref().filter(|member| !member.user.bot);
        Ok::<_, DiscordError>(member.map(|member| Present {
            user_id: user_id.clone(),
            role_ids: member.role_ids().map(str::to_string).collect(),
        }))
    };
    let name = format!("{guild_id}:{user_id}");
    match PRESENT.get(&name, false, described).await {
        Ok(found) => (*found).clone(),
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre en vocal illisible");
            None
        }
    }
}

impl Server {
    async fn pay(&self, member: &Present, channel_id: &str) {
        let Self {
            engine,
            guild_id,
            gains,
            settings,
            boosts,
        } = self;
        let Present { user_id, role_ids } = member;
        if gains.ignores_one_of(role_ids) || self.is_too_silent(user_id).await {
            return;
        }
        let settings = settings.as_ref();
        if places::is_kept_out(settings, guild_id, user_id, role_ids, channel_id).await {
            return;
        }
        let multiplier = gains.multiplier_of(role_ids) * boosts.multiplier_for(user_id, Utc::now());
        let amount = (f64::from(gains.vocal_xp_per_min) * multiplier).floor() as i64;
        if amount <= 0 {
            return;
        }
        let voice = Activity::Voice;
        let who = (user_id.as_str(), role_ids.as_slice());
        if let Err(error) = give_xp(engine, guild_id, who, amount, None, voice).await {
            tracing::error!(%error, guild_id, user_id, "XP du vocal non donnée");
        }
        activity_coins::give(engine, guild_id, user_id, voice).await;
    }

    /// Whether the member is muted or deafened, where the server gives nothing for it.
    async fn is_too_silent(&self, user_id: &str) -> bool {
        let (needs_voice, needs_ears) = (
            self.gains.voice_require_unmuted,
            self.gains.voice_require_undeafened,
        );
        if !needs_voice && !needs_ears {
            return false;
        }
        match voice_silence::of(&self.guild_id, user_id).await {
            Ok(silence) => (needs_voice && silence.is_muted) || (needs_ears && silence.is_deafened),
            Err(error) => {
                let guild_id = &self.guild_id;
                tracing::warn!(%error, guild_id, user_id, "micro du membre inconnu");
                true
            }
        }
    }
}
