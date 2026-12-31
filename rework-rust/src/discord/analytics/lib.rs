//! What the bot counts of a server and shows of it: what its members do and what their
//! messages hold, written every minute by [`waiting`]; what its channels are and were; and
//! the channels whose name holds a figure, whose settings are in `guild_stat_channels`.
mod activity;
mod asset_sources;
mod bridges;
mod channel_registry;
mod commands;
mod consent;
mod content;
mod conversations;
mod live;
mod members;
mod old_messages;
mod scheduled;
mod stat_channels;
mod voice;
mod waiting;
mod words;

pub use asset_sources::servers::owner_of_emoji;
pub use bridges::{Relayed, count_relayed};

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::{
    messages::places,
    module::{Command, Listener, Module, Requested, Task},
};

/// As in the registry of the modules.
const ANALYTICS: &str = "analytics";
/// The messages, with their text.
const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("serverstats", |call| {
            Box::pin(commands::server_stats::run(call))
        }),
        Command::typed("stats", |call| Box::pin(commands::member_stats::run(call))),
        Command::typed("invites", |call| Box::pin(commands::invites::run(call)))
            .completed_by(|call| Box::pin(commands::invites::complete(call))),
        Command::typed("widget", |call| Box::pin(commands::widget::run(call))),
        Command::typed("pulse", |call| Box::pin(commands::pulse::run(call))),
    ],
    listeners: &[
        Listener::to(
            &[EventType::MemberAdd, EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(stat_channels::on_member_moved(heard)),
        ),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(activity::messages::on_message(heard)),
        ),
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(content::on_message(heard))
        }),
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(words::on_message(heard))
        }),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(live::on_message(heard)),
        ),
        Listener::to(
            &[EventType::MemberAdd, EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(live::on_member_moved(heard)),
        ),
        // What isn't counted is noted all the same: the hours it is in can't be measured.
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(conversations::on_message(heard))
        })
        .even_when_off(),
        Listener::to(
            &[EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(conversations::on_departure(heard)),
        )
        .even_when_off(),
        Listener::to(
            &[EventType::MessageUpdate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(content::on_edit(heard)),
        ),
        Listener::to(
            &[
                EventType::ReactionAdd,
                EventType::ReactionRemove,
                EventType::ReactionRemoveAll,
            ],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(content::on_reaction(heard)),
        ),
        Listener::to(
            &[EventType::ReactionAdd, EventType::ReactionRemove],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(activity::reactions::on_reaction(heard)),
        ),
        Listener::to(&[EventType::ThreadCreate], Intents::GUILDS, |heard| {
            Box::pin(activity::threads::on_thread(heard))
        }),
        Listener::to(
            &[EventType::VoiceStateUpdate],
            Intents::GUILDS.union(Intents::GUILD_VOICE_STATES),
            |heard| Box::pin(voice::on_voice(heard)),
        ),
        Listener::to(
            &[
                EventType::MemberAdd,
                EventType::MemberRemove,
                EventType::MemberUpdate,
            ],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(members::on_member(heard)),
        )
        .even_when_off(),
        Listener::to(&[EventType::GuildCreate], Intents::GUILDS, |heard| {
            Box::pin(async move {
                members::bots::on_server_found(heard);
                asset_sources::servers::on_change(heard);
                places::on_change(heard);
                conversations::on_change(heard).await;
                channel_registry::on_server_found(heard).await
            })
        })
        .even_when_off(),
        Listener::to(
            &[EventType::ChannelDelete, EventType::GuildDelete],
            Intents::GUILDS,
            |heard| {
                Box::pin(async move {
                    asset_sources::servers::on_change(heard);
                    conversations::on_change(heard).await;
                    Ok(())
                })
            },
        )
        .even_when_off(),
        Listener::to(
            &[
                EventType::ChannelCreate,
                EventType::ChannelUpdate,
                EventType::ChannelDelete,
                EventType::ThreadCreate,
                EventType::ThreadUpdate,
                EventType::ThreadDelete,
            ],
            Intents::GUILDS,
            |heard| Box::pin(channel_registry::on_channel(heard)),
        ),
        // Turned on later, the module needs them all the same.
        Listener::to(
            &[
                EventType::GuildUpdate,
                EventType::GuildEmojisUpdate,
                EventType::GuildStickersUpdate,
            ],
            Intents::GUILDS.union(Intents::GUILD_EMOJIS_AND_STICKERS),
            |heard| {
                Box::pin(async move {
                    asset_sources::servers::on_change(heard);
                    Ok(())
                })
            },
        )
        .even_when_off(),
        Listener::to(
            &[
                EventType::ChannelCreate,
                EventType::ThreadCreate,
                EventType::ThreadListSync,
            ],
            Intents::GUILDS,
            |heard| {
                Box::pin(async move {
                    places::on_change(heard);
                    Ok(())
                })
            },
        )
        .even_when_off(),
        Listener::to(&[EventType::InteractionCreate], Intents::empty(), |heard| {
            Box::pin(members::on_interaction(heard))
        }),
    ],
    tasks: &[
        Task {
            name: "stat-channels",
            times: "*/10 * * * *",
            run: |engine| Box::pin(stat_channels::rename_everywhere(engine)),
        },
        // The TypeScript bot has a timer for it, not a planned task.
        Task {
            name: "voice-together",
            times: "* * * * *",
            run: |engine| Box::pin(voice::together::look_everywhere(engine)),
        },
        // Two timers of the TypeScript bot in one.
        Task {
            name: "conversations",
            times: "* * * * *",
            run: |engine| Box::pin(conversations::look_back(engine)),
        },
        // Two timers of the TypeScript bot, the second only when it starts.
        Task {
            name: "asset-sources",
            times: "* * * * *",
            run: |engine| Box::pin(asset_sources::resolve_some(engine)),
        },
        Task {
            name: "old-messages",
            times: "*/5 * * * *",
            run: |engine| Box::pin(old_messages::go_on(engine)),
        },
        Task {
            name: "activity-10min-snapshot",
            times: "*/10 * * * *",
            run: |engine| Box::pin(scheduled::activity_snapshot::measure_everywhere(engine)),
        },
        Task {
            name: "analytics-alerts",
            times: "*/5 * * * *",
            run: |engine| Box::pin(scheduled::alerts::weigh_everywhere(engine)),
        },
        Task {
            name: "analytics-reports",
            times: "*/5 * * * *",
            run: |engine| Box::pin(scheduled::reports::send_due(engine)),
        },
        // Only goes on at three in the morning in Paris.
        Task {
            name: "pulse-snapshot",
            times: "0 * * * *",
            run: |engine| Box::pin(scheduled::pulse::score_everywhere(engine)),
        },
        Task {
            name: "word-stats-prune",
            times: "45 3 * * *",
            run: |engine| Box::pin(scheduled::old_lines::erase_words(engine)),
        },
        Task {
            name: "stats-retention-prune",
            times: "5 4 * * *",
            run: |engine| Box::pin(scheduled::old_lines::erase_statistics(engine)),
        },
    ],
    requests: &[
        // The dashboard just changed them.
        Requested {
            name: "stat_channels_rename",
            run: |request| Box::pin(stat_channels::on_request(request)),
        },
        Requested {
            name: "word_stats_turned_on",
            run: |request| Box::pin(old_messages::on_words_turned_on(request)),
        },
        // Asked by the TypeScript bot, which holds the WebSocket of the dashboard.
        Requested {
            name: "analytics_live",
            run: |request| Box::pin(live::snapshot::on_request(request)),
        },
    ],
    before_stop: Some(|engine| {
        Box::pin(async move {
            conversations::keep_for_next_start(engine).await;
            waiting::write_before_stop(engine).await;
        })
    }),
    ..Module::of(Some(ANALYTICS))
};
