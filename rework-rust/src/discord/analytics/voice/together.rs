//! Who spends time in voice with whom (`voiceCoPresenceService.ts`): looked at every
//! minute rather than worked out from the stays, a restart forgets nothing and counts
//! nothing twice.
use runique::prelude::{AEngine, HashMap};

use crate::{
    consent,
    members::bots,
    waiting::{Moment, count},
};
use discord_shared::{
    checks::failures::Failed,
    server::servers,
    voices::{afk_channel, voice},
};

/// Beyond it, a stage or a great event: nobody is really with each of the others.
const MOST_TOGETHER: usize = 25;

pub async fn look_everywhere(engine: &AEngine) -> Result<(), Failed> {
    let moment = Moment::now();
    for (guild_id, places) in voice::kept(servers::is_served_here) {
        if voice::is_known(&guild_id) {
            look_in(engine, &guild_id, &places, moment).await;
        }
    }
    Ok(())
}

/// `places` is the channel of each member in voice.
async fn look_in(
    engine: &AEngine,
    guild_id: &str,
    places: &HashMap<String, String>,
    moment: Moment,
) {
    let Ok(guild) = guild_id.parse::<u64>() else {
        return;
    };
    let mut channels: HashMap<&str, Vec<u64>> = HashMap::new();
    for (member_id, channel_id) in places {
        if let Ok(member) = member_id.parse() {
            channels.entry(channel_id).or_default().push(member);
        }
    }
    channels.retain(|_, members| members.len() > 1);
    if channels.is_empty() || !consent::is_counted(engine, guild_id).await {
        return;
    }
    let Ok(afk_id) = afk_channel::of(guild_id).await else {
        return;
    };
    for (channel_id, there) in channels {
        if afk_id.as_deref() == Some(channel_id) {
            continue;
        }
        let mut members = Vec::with_capacity(there.len());
        for member in there {
            if !bots::is_one(engine, guild_id, member).await {
                members.push(member);
            }
        }
        if members.len() > MOST_TOGETHER {
            continue;
        }
        count(engine, |waiting| {
            for (place, one) in members.iter().enumerate() {
                for other in &members[place + 1..] {
                    waiting.add_minute_together(guild, *one, *other, moment);
                }
            }
        });
    }
}
