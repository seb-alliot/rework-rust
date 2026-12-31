//! The journals of a server: what becomes of its messages is told in the channels it chose
//! (`journal`), and kept for the dashboard if it wants so (`archive`). So is what changes in
//! its channels, its roles and its members (`structure`, `changes_kept`), who comes and goes
//! (`members`), who speaks (`voice`) and what the staff does by hand (`moderation`). The
//! module also has `/transcript`, `/audit` and the buttons of its journals.
mod archive;
mod audit_feed;
mod changes_kept;
mod entity_cards;
mod journal;
mod kept_settings;
mod known_names;
mod members;
mod messages;
mod moderation;
mod reactions;
mod security_audit;
mod server_tag;
mod structure;
mod texts;
mod transcripts;
mod voice;
mod waiting_lines;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::{
    messages::places,
    module::{Command, Component, CustomId, Listener, Module, Requested, Task},
};

/// As in the registry of the modules.
const LOGS: &str = "logs";
/// The messages, with their text.
const WRITTEN: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("transcript", |call| Box::pin(transcripts::transcript(call))),
        Command::on_message(transcripts::from_message::FROM_HERE, |call| {
            Box::pin(transcripts::from_message::from_here(call))
        }),
        Command::on_message(transcripts::from_message::WITH_CONTEXT, |call| {
            Box::pin(transcripts::from_message::with_context(call))
        }),
        Command::typed("audit", |call| Box::pin(security_audit::audit(call))),
    ],
    components: &[Component::button(
        CustomId::StartsWith(entity_cards::PREFIX),
        |call| Box::pin(entity_cards::show(call)),
    )],
    listeners: &[
        // Turned on later, the module needs them all the same.
        Listener::to(
            &[
                EventType::GuildCreate,
                EventType::GuildUpdate,
                EventType::ChannelCreate,
                EventType::ChannelUpdate,
                EventType::ThreadCreate,
                EventType::ThreadUpdate,
                EventType::ThreadListSync,
            ],
            Intents::GUILDS,
            |heard| {
                Box::pin(async move {
                    places::on_change(heard);
                    known_names::on_change(heard);
                    Ok(())
                })
            },
        )
        .even_when_off(),
        Listener::to(
            &[
                EventType::GuildCreate,
                EventType::GuildDelete,
                EventType::ChannelCreate,
                EventType::ChannelUpdate,
                EventType::ChannelDelete,
                EventType::RoleCreate,
                EventType::RoleUpdate,
                EventType::RoleDelete,
                EventType::MemberAdd,
                EventType::MemberUpdate,
                EventType::MemberRemove,
            ],
            Intents::GUILDS.union(Intents::GUILD_MEMBERS),
            |heard| Box::pin(structure::on_change(heard)),
        )
        .even_when_off(),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| {
                Box::pin(async move {
                    audit_feed::on_entry(heard);
                    Ok(())
                })
            },
        ),
        Listener::to(
            &[EventType::GuildAuditLogEntryCreate],
            Intents::GUILD_MODERATION,
            |heard| Box::pin(moderation::on_entry(heard)),
        ),
        Listener::to(
            &[EventType::ReactionAdd],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(reactions::on_added(heard)),
        ),
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(messages::on_message(heard))
        }),
        // One after the other: the archive writes the new words over the old ones.
        Listener::to(&[EventType::MessageUpdate], WRITTEN, |heard| {
            Box::pin(async move {
                let told = messages::on_edit(heard).await;
                archive::on_edit(heard).await?;
                told
            })
        }),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(messages::on_deletion(heard)),
        ),
        Listener::to(&[EventType::MessageCreate], WRITTEN, |heard| {
            Box::pin(archive::on_message(heard))
        }),
        Listener::to(
            &[EventType::MessageDelete, EventType::MessageDeleteBulk],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(archive::on_deletion(heard)),
        ),
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(members::on_arrival(heard))
        }),
        Listener::to(
            &[EventType::MemberRemove],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(members::on_departure(heard)),
        ),
        Listener::to(
            &[EventType::MemberUpdate],
            Intents::GUILD_MEMBERS,
            |heard| Box::pin(members::on_change(heard)),
        ),
        Listener::to(
            &[EventType::MessageCreate],
            Intents::GUILD_MESSAGES,
            |heard| Box::pin(members::on_message(heard)),
        ),
        Listener::to(
            &[EventType::InviteCreate, EventType::InviteDelete],
            Intents::GUILD_INVITES,
            |heard| Box::pin(members::invitations::on_change(heard)),
        ),
        Listener::to(
            &[EventType::VoiceStateUpdate],
            Intents::GUILDS.union(Intents::GUILD_VOICE_STATES),
            |heard| Box::pin(voice::on_change(heard)),
        ),
    ],
    tasks: &[
        Task {
            name: "member-counts-flush",
            times: "* * * * *",
            run: |engine| {
                Box::pin(async move {
                    members::write_counts(&engine.db).await;
                    Ok(())
                })
            },
        },
        Task {
            name: "server-invites-read",
            times: "* * * * *",
            run: |engine| Box::pin(members::invitations::read_new_servers(engine)),
        },
        Task {
            name: "message-logs-prune",
            times: "30 3 * * *",
            run: |engine| Box::pin(archive::old_lines::erase_messages(engine)),
        },
        Task {
            name: "audit-events-prune",
            times: "35 3 * * *",
            run: |engine| Box::pin(archive::old_lines::erase_changes(engine)),
        },
    ],
    requests: &[Requested {
        name: "server_tag_changed",
        run: |request| Box::pin(server_tag::on_change(request)),
    }],
    before_stop: Some(|engine| {
        Box::pin(async move {
            members::write_counts(&engine.db).await;
            journal::lines::write_before_stop(&engine.db).await;
            archive::write_before_stop(&engine.db).await;
            changes_kept::write_before_stop(&engine.db).await;
        })
    }),
    ..Module::of(Some(LOGS))
};
