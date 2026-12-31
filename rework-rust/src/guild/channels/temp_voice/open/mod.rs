//! The temporary channels that are open. What the panel must know of each at every click
//! is in memory, by channel; the table holds what a restart must not lose.
mod memory;
mod table;

use runique::prelude::HashMap;

pub use self::{
    memory::{change, forget, ids_of, is_open, keep, read},
    table::{
        add, of_servers, remove, reserved_role, save_owner, save_panel_state, save_reserved_role,
        save_write_exceptions, save_write_mode, server_of,
    },
};
use crate::{
    generators::{Generator, policy_of},
    renaming::Renames,
    requests::AccessRequests,
    rights::Visibility,
    writing::{Origins, WriteMode},
};

#[derive(Clone)]
pub struct TempChannel {
    pub guild_id: String,
    pub owner_id: String,
    /// The generator that opened it; `None` for a channel from before it was remembered.
    pub generator_id: Option<String>,
    /// The mode set on it; `None` when the category decides.
    pub write_mode: Option<WriteMode>,
    /// The members who write, or don't, whatever the mode.
    pub write_exceptions: HashMap<String, bool>,
    /// The one chosen in its panel, else that of its generator.
    pub visibility: Option<Visibility>,
    /// Reserved for members by name: nothing else tells it from a lock, and settings
    /// applied to it must not open it again. A restart forgets it, as in the bot.
    pub is_reserved_for_members: bool,
    /// The message of its panel, once found.
    pub panel_id: Option<String>,
    /// When its owner left the voice channel, in milliseconds.
    pub owner_left_at: Option<i64>,
    pub renames: Renames,
    pub requests: AccessRequests,
    pub origins: Origins,
}

impl TempChannel {
    /// One that was just opened.
    pub fn new(guild_id: &str, owner_id: &str, generator: &Generator) -> Self {
        Self {
            guild_id: guild_id.to_string(),
            owner_id: owner_id.to_string(),
            generator_id: Some(generator.channel_id.clone()),
            write_mode: generator.policy.text_chat.write_mode(),
            write_exceptions: HashMap::new(),
            visibility: None,
            is_reserved_for_members: false,
            panel_id: None,
            owner_left_at: None,
            renames: Renames::default(),
            requests: AccessRequests::default(),
            origins: Origins::default(),
        }
    }

    /// Who sees it: what was chosen for it, else what its generator says.
    pub fn visibility_in_fact(&self, generators: &[Generator]) -> Visibility {
        let of_generator = || {
            let policy = policy_of(generators, self.generator_id.as_deref());
            policy.map(|policy| policy.visibility).unwrap_or_default()
        };
        self.visibility.unwrap_or_else(of_generator)
    }
}
