//! What a module of the bot does, declared in one place: `docs/bot-modules.md` shows
//! how. `discord_bot` reads these tables and does everything common around them.
use runique::prelude::{AEngine, BoxFuture, serde_json::Value};
use twilight_model::{
    application::command::CommandType,
    gateway::{
        Intents,
        event::{Event, EventType},
    },
};

use super::{
    calls::{CommandCall, ComponentCall, FormCall},
    failures::Failed,
};

pub type Answer<'a> = BoxFuture<'a, Result<(), Failed>>;

/// What handles a `C`, written `|call| Box::pin(vote(call))`.
pub type Run<C> = for<'a> fn(&'a C) -> Answer<'a>;

pub struct Module {
    /// As in the registry of the modules. Without one, only commands can be declared,
    /// unless one of them leads the rest.
    pub key: Option<&'static str>,
    /// Without a key: the command (`/reminder`) that is taken over with all the rest.
    pub led_by: Option<&'static str>,
    pub commands: &'static [Command],
    /// Exactly the `interactionPrefixes` the registry gives the module: only the
    /// components named so stop with it and are counted. The others are its own all the
    /// same, and `UNDECLARED_PREFIXES` of the TypeScript bot must name them.
    pub registered_prefixes: &'static [&'static str],
    /// Those of its components the registry gives to another module, each with that module:
    /// they stop with it, and are counted under it.
    pub prefixes_of_others: &'static [(&'static str, &'static str)],
    pub components: &'static [Component],
    pub forms: &'static [SentForm],
    pub listeners: &'static [Listener],
    pub tasks: &'static [Task],
    /// What the dashboard asks, which only the memory of the bot can answer.
    pub requests: &'static [Requested],
    /// Writes what the module still holds in memory, when the bot stops: once nothing
    /// comes in any more.
    pub before_stop: Option<for<'a> fn(&'a AEngine) -> BoxFuture<'a, ()>>,
}

impl Module {
    /// A module that does nothing yet.
    pub const fn of(key: Option<&'static str>) -> Self {
        Self {
            key,
            led_by: None,
            commands: &[],
            registered_prefixes: &[],
            prefixes_of_others: &[],
            components: &[],
            forms: &[],
            listeners: &[],
            tasks: &[],
            requests: &[],
            before_stop: None,
        }
    }

    /// The same, for what is in no module of the registry: it follows its `command`,
    /// written with its slash.
    pub const fn led_by(command: &'static str) -> Self {
        Self {
            led_by: Some(command),
            ..Self::of(None)
        }
    }

    /// The name that says which bot has all this, in what the two bots share.
    pub fn shared_as(&self) -> Option<&'static str> {
        self.key.or(self.led_by)
    }
}

/// Where a command is found.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Typed,
    /// In the menu of a member.
    OnMember,
    /// In the menu of a message.
    OnMessage,
}

impl Place {
    pub fn of(kind: CommandType) -> Option<Self> {
        match kind {
            CommandType::ChatInput => Some(Self::Typed),
            CommandType::User => Some(Self::OnMember),
            CommandType::Message => Some(Self::OnMessage),
            _ => None,
        }
    }
}

pub struct Command {
    pub name: &'static str,
    pub place: Place,
    pub run: Run<CommandCall>,
    /// What completes the option being typed.
    pub complete: Option<Run<CommandCall>>,
}

impl Command {
    pub const fn typed(name: &'static str, run: Run<CommandCall>) -> Self {
        Self::found(Place::Typed, name, run)
    }

    pub const fn on_member(name: &'static str, run: Run<CommandCall>) -> Self {
        Self::found(Place::OnMember, name, run)
    }

    pub const fn on_message(name: &'static str, run: Run<CommandCall>) -> Self {
        Self::found(Place::OnMessage, name, run)
    }

    const fn found(place: Place, name: &'static str, run: Run<CommandCall>) -> Self {
        Self {
            name,
            place,
            run,
            complete: None,
        }
    }

    pub const fn completed_by(mut self, complete: Run<CommandCall>) -> Self {
        self.complete = Some(complete);
        self
    }
}

/// The name a component is sent under.
#[derive(Clone, Copy)]
pub enum CustomId {
    Is(&'static str),
    StartsWith(&'static str),
}

impl CustomId {
    pub fn is_of(self, custom_id: &str) -> bool {
        match self {
            Self::Is(name) => custom_id == name,
            Self::StartsWith(prefix) => custom_id.starts_with(prefix),
        }
    }
}

/// A button, or a menu of a message.
pub struct Component {
    pub id: CustomId,
    pub is_menu: bool,
    pub run: Run<ComponentCall>,
}

impl Component {
    pub const fn button(id: CustomId, run: Run<ComponentCall>) -> Self {
        Self {
            id,
            is_menu: false,
            run,
        }
    }

    pub const fn menu(id: CustomId, run: Run<ComponentCall>) -> Self {
        Self {
            id,
            is_menu: true,
            run,
        }
    }
}

pub struct SentForm {
    pub id: CustomId,
    pub run: Run<FormCall>,
}

impl SentForm {
    pub const fn new(id: CustomId, run: Run<FormCall>) -> Self {
        Self { id, run }
    }
}

/// Something that happened on Discord.
pub struct Heard {
    pub engine: AEngine,
    /// `None` for what happens outside of the servers.
    pub guild_id: Option<String>,
    /// The voice channel its member was in until this event.
    pub voice_before: Option<String>,
    /// Grows with each event of the server: two of them may be handled the other way round.
    pub turn: u64,
    pub event: Event,
}

pub struct Listener {
    pub events: &'static [EventType],
    /// What to ask of Discord to be sent these events.
    pub intents: Intents,
    pub is_heard_when_off: bool,
    pub run: Run<Heard>,
}

impl Listener {
    pub const fn to(events: &'static [EventType], intents: Intents, run: Run<Heard>) -> Self {
        Self {
            events,
            intents,
            is_heard_when_off: false,
            run,
        }
    }

    /// Runs even on the servers where the module is off: to forget who left, say.
    pub const fn even_when_off(mut self) -> Self {
        self.is_heard_when_off = true;
        self
    }
}

/// What a module does at set times, for all the servers at once.
pub struct Task {
    /// As in `apps/bot/src/events/crons.ts`: it sets the second the task starts at.
    pub name: &'static str,
    /// Five cron fields, read on the clock of the machine as the TypeScript bot does.
    pub times: &'static str,
    pub run: Run<AEngine>,
}

/// Sent by the dashboard with `base_redis::asked_of_bot::ask`.
pub struct Request {
    pub engine: AEngine,
    pub guild_id: String,
    pub body: Value,
}

pub struct Requested {
    /// Unlike any other, whatever its module.
    pub name: &'static str,
    /// Gives what is answered to the dashboard, refusals included; a failure is only told
    /// as such.
    pub run: for<'a> fn(&'a Request) -> BoxFuture<'a, Result<Value, Failed>>,
}
