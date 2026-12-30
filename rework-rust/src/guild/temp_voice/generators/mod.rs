//! The generators of a server: the voice channels that open one of their own to whoever
//! enters.
mod naming;
mod policy;

use runique::prelude::serde_json::Value;

pub use self::{
    naming::channel_name,
    policy::{MOST_SEATS, OwnerPower, Policy, TextChat},
};
use crate::{presentation::Looks, settings::ServerSettings};

pub struct Generator {
    pub channel_id: String,
    pub category_id: Option<String>,
    /// As it was saved: [`channel_name`] makes a name of it.
    pub name_template: String,
    pub required_role_id: Option<String>,
    pub policy: Policy,
    /// The main one of the server, which may have none.
    pub is_main: bool,
    /// What it shows its own way, which counts only when the server lets it.
    pub looks: Looks,
}

fn filled(id: Option<&str>) -> Option<String> {
    id.filter(|id| !id.is_empty()).map(str::to_string)
}

/// The main one, then those added to it.
pub fn of_server(settings: &ServerSettings, guild_id: &str) -> Vec<Generator> {
    let usual = Policy::of(settings.temp_voice_defaults.as_ref(), guild_id);
    let main = filled(settings.temp_voice_channel_id.as_deref()).map(|channel_id| Generator {
        channel_id,
        category_id: filled(settings.temp_voice_category_id.as_deref()),
        name_template: settings.temp_voice_name_template.clone(),
        required_role_id: filled(settings.temp_voice_required_role_id.as_deref()),
        policy: usual.clone(),
        is_main: true,
        looks: Looks::default(),
    });
    let added = settings.temp_voice_generators.as_ref();
    let added = added.and_then(Value::as_array).into_iter().flatten();
    let added = added.filter_map(|saved| {
        let text = |name: &str| saved.get(name).and_then(Value::as_str);
        Some(Generator {
            channel_id: text("channelId")?.to_string(),
            category_id: filled(text("categoryId")),
            name_template: text("nameTemplate").unwrap_or_default().to_string(),
            required_role_id: filled(text("requiredRoleId")),
            // Who sees the channels and whether members keep their own settings are the
            // server's alone.
            policy: Policy {
                visibility: usual.visibility,
                keeps_own_settings: usual.keeps_own_settings,
                ..Policy::of(Some(saved), guild_id)
            },
            is_main: false,
            looks: Looks::of(saved),
        })
    });
    main.into_iter().chain(added).collect()
}

/// The policy a channel follows: that of the generator that opened it, else of the main
/// one. `None` when neither is there any more.
pub fn policy_of<'a>(
    generators: &'a [Generator],
    generator_id: Option<&str>,
) -> Option<&'a Policy> {
    let opened_it = |one: &&Generator| Some(one.channel_id.as_str()) == generator_id;
    let own = generators.iter().find(opened_it);
    let followed = own.or_else(|| generators.iter().find(|one| one.is_main));
    followed.map(|one| &one.policy)
}
