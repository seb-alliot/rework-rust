//! What happens on Discord and starts automations. Each event keeps the name and the shape it
//! has on the bus of the TypeScript bot (`eventBus.types.ts`), as runs are kept with it.
//!
//! What only the TypeScript bot or another module tells of comes through `workflow_event`:
//! the tag of the server, the invitation used, the milestones, the health of the channels.
// Bot: eventBusBridge.ts, workflow.module.ts.
mod arrivals;
mod bans;
pub mod echoes;
mod member_changes;
mod message_memory;
mod messages;
mod reaction_counts;
mod reactions;
mod role_names;
mod structure;
mod voice;

use runique::prelude::{Utc, serde_json::Value};
use twilight_model::{
    gateway::{Intents, event::EventType},
    util::Timestamp,
};

use crate::launching;
use discord_shared::{
    module::{Heard, Listener},
    server::members_before,
};

const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub const LISTENERS: &[Listener] = &[
    // Turned on later, the module needs to know what the members were all the same.
    Listener::to(
        &[
            EventType::GuildCreate,
            EventType::GuildDelete,
            EventType::MemberAdd,
            EventType::MemberUpdate,
            EventType::MemberRemove,
            EventType::RoleDelete,
        ],
        Intents::GUILDS.union(Intents::GUILD_MEMBERS),
        |heard| Box::pin(member_changes::on_change(heard)),
    )
    .even_when_off(),
    Listener::to(
        &[
            EventType::MessageCreate,
            EventType::ReactionAdd,
            EventType::VoiceStateUpdate,
            EventType::InteractionCreate,
        ],
        Intents::GUILD_MESSAGES
            .union(Intents::GUILD_MESSAGE_REACTIONS)
            .union(Intents::GUILD_VOICE_STATES),
        |heard| {
            Box::pin(async move {
                members_before::meet_who_acts(heard);
                Ok(())
            })
        },
    ),
    Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
        Box::pin(arrivals::on_arrival(heard))
    }),
    Listener::to(
        &[EventType::MemberRemove],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(arrivals::on_departure(heard)),
    ),
    Listener::to(
        &[EventType::BanAdd, EventType::BanRemove],
        Intents::GUILD_MODERATION,
        |heard| Box::pin(bans::on_change(heard)),
    ),
    Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
        Box::pin(messages::on_message(heard))
    }),
    Listener::to(&[EventType::MessageUpdate], WRITTEN, |heard| {
        Box::pin(messages::on_edit(heard))
    }),
    // Those removed many at a time start nothing, as in the TypeScript bot.
    Listener::to(
        &[EventType::MessageDelete],
        Intents::GUILD_MESSAGES,
        |heard| Box::pin(messages::on_deletion(heard)),
    ),
    Listener::to(
        &[
            EventType::ReactionAdd,
            EventType::ReactionRemove,
            EventType::ReactionRemoveAll,
            EventType::ReactionRemoveEmoji,
        ],
        Intents::GUILD_MESSAGE_REACTIONS,
        |heard| Box::pin(reactions::on_reaction(heard)),
    ),
    Listener::to(
        &[EventType::VoiceStateUpdate],
        Intents::GUILDS.union(Intents::GUILD_VOICE_STATES),
        |heard| Box::pin(voice::on_move(heard)),
    ),
    Listener::to(
        &[
            EventType::ThreadCreate,
            EventType::ChannelCreate,
            EventType::ChannelDelete,
        ],
        Intents::GUILDS,
        |heard| Box::pin(structure::on_channel(heard)),
    ),
    Listener::to(
        &[EventType::InviteCreate],
        Intents::GUILD_INVITES,
        |heard| Box::pin(structure::on_invitation(heard)),
    ),
    // The names of the roles must stay known: Discord doesn't say the one of a role that goes.
    Listener::to(
        &[
            EventType::GuildCreate,
            EventType::GuildDelete,
            EventType::RoleCreate,
            EventType::RoleUpdate,
            EventType::RoleDelete,
        ],
        Intents::GUILDS,
        |heard| Box::pin(structure::on_role(heard)),
    )
    .even_when_off(),
];

/// Hands `event` over to the automations of the server, if one listens to it: `payload` is
/// only made then. Whether the module is on is seen to by `launching`.
async fn start(
    heard: &Heard,
    guild_id: &str,
    event: &'static str,
    payload: impl FnOnce() -> Value,
) {
    let engine = &heard.engine;
    if launching::is_wanted(engine, guild_id, event).await {
        launching::dispatch_soon(engine, guild_id, event, payload());
    }
}

/// As JavaScript counts time.
fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn in_ms(at: Timestamp) -> i64 {
    at.as_micros() / 1000
}
