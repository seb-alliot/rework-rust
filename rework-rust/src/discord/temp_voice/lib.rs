//! The temporary voice channels on Discord: a member enters a generator, gets a channel of
//! their own, and it goes once empty. The rules are in `guild_temp_voice`; here they are
//! read from Discord and written there.
//!
//! What changes a channel first waits for its turn ([`turns`]), then reads the channel as it
//! is ([`channel::OnDiscord`]): its members, its owner and its category change it at once.
pub mod access_requests;
pub mod actions;
pub mod around;
pub mod channel;
pub mod clicks;
mod from_dashboard;
mod gathering;
pub mod journal;
mod life;
pub mod own_settings;
pub mod ownership;
pub mod panel;
mod sent_message;
pub mod sub_panels;
mod texts;
pub mod turns;
pub mod writing;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Component, CustomId, Listener, Module, SentForm, Task};

/// As in the registry of the modules: the temporary channels go with the threads.
const AUTO_THREAD: &str = "auto_thread";

const TO_KNOW_WHO_IS_THERE: Intents = Intents::GUILDS.union(Intents::GUILD_VOICE_STATES);

const ANY_OF_THE_PANEL: CustomId = CustomId::StartsWith(panel::PREFIX);

pub static MODULE: Module = Module {
    components: &[
        Component::button(ANY_OF_THE_PANEL, |call| Box::pin(clicks::button(call))),
        Component::menu(ANY_OF_THE_PANEL, |call| Box::pin(clicks::menu(call))),
    ],
    forms: &[SentForm::new(ANY_OF_THE_PANEL, |call| {
        Box::pin(clicks::form(call))
    })],
    listeners: &[
        // The channels already open are found again whether the module is on or not.
        Listener::to(&[EventType::GuildCreate], TO_KNOW_WHO_IS_THERE, |heard| {
            Box::pin(life::on_server_found(heard))
        })
        .even_when_off(),
        Listener::to(&[EventType::GuildDelete], Intents::GUILDS, |heard| {
            Box::pin(life::on_server_left(heard))
        })
        .even_when_off(),
        Listener::to(
            &[EventType::VoiceStateUpdate],
            TO_KNOW_WHO_IS_THERE,
            |heard| Box::pin(life::on_voice(heard)),
        ),
        Listener::to(&[EventType::ChannelUpdate], Intents::GUILDS, |heard| {
            Box::pin(life::on_channel_changed(heard))
        }),
        Listener::to(&[EventType::ChannelDelete], Intents::GUILDS, |heard| {
            Box::pin(life::on_channel_removed(heard))
        })
        .even_when_off(),
    ],
    tasks: &[Task {
        name: "temp-voice-writing",
        times: "*/5 * * * *",
        run: |engine| Box::pin(life::realign_all(engine)),
    }],
    requests: from_dashboard::REQUESTS,
    ..Module::of(Some(AUTO_THREAD))
};
