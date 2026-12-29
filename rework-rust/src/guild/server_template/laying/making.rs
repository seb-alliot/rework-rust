//! A channel or a role of the plan, taken or made. By identifier, never by name: one that
//! was renamed would be made twice, and that of something else taken.
use runique::prelude::*;

use super::{Item, Laying};
use crate::{
    known_ids::remember,
    plan::{self, Kind},
};
use base_discord::server_content::{
    channel_changes::{self, ChannelSettings},
    channel_rules::NewRule,
    channels::{self, Found},
    role_changes::{self, RoleSettings},
    server::{self, kind},
};
use base_web::response::Failure;

/// What a channel is made with, when it has to be.
#[derive(Default)]
pub struct Wanted {
    pub parent_id: Option<String>,
    pub rules: Option<Vec<NewRule>>,
    /// That of the plan otherwise.
    pub name: Option<String>,
    pub user_limit: Option<u32>,
}

pub struct Kept {
    pub channel: Found,
    pub created: bool,
}

impl Laying<'_> {
    pub fn name_of(&self, key: &str) -> String {
        plan::find(key).map_or_else(String::new, |item| item.name(self.asked.lang))
    }

    /// The channel `chosen` in the settings, or the one known as `key`, when it still
    /// does; one made as `wanted` otherwise.
    pub async fn channel(
        &mut self,
        key: &'static str,
        chosen: Option<String>,
        wanted: Wanted,
    ) -> Result<Kept, Failure> {
        let of_plan = plan::find(key).map_or(Kind::Text, |item| item.kind);
        let already = self.already_there(key, chosen, of_plan).await?;
        let created = already.is_none();
        let channel = match already {
            Some(channel) => channel,
            None => {
                let settings = ChannelSettings {
                    name: Some(wanted.name.unwrap_or_else(|| self.name_of(key))),
                    kind: Some(match of_plan {
                        Kind::Category => kind::CATEGORY,
                        Kind::Voice => kind::VOICE,
                        _ => kind::TEXT,
                    }),
                    parent_id: wanted.parent_id,
                    rules: wanted.rules,
                    user_limit: wanted.user_limit,
                    ..ChannelSettings::default()
                };
                channel_changes::create(self.guild_id(), &settings, &self.asked.reason).await?
            }
        };
        self.write_down(key, &channel.id, &channel.name, created)
            .await;
        Ok(Kept { channel, created })
    }

    /// The same for a category; gives its identifier.
    pub async fn category(
        &mut self,
        key: &'static str,
        chosen: Option<String>,
        rules: Option<Vec<NewRule>>,
    ) -> Result<String, Failure> {
        let wanted = Wanted {
            rules,
            ..Wanted::default()
        };
        Ok(self.channel(key, chosen, wanted).await?.channel.id)
    }

    fn candidates(&self, key: &str, chosen: Option<String>) -> Vec<String> {
        let known = self.known.get(key).cloned();
        chosen.into_iter().chain(known).collect()
    }

    pub async fn already_there(
        &self,
        key: &str,
        chosen: Option<String>,
        of_plan: Kind,
    ) -> Result<Option<Found>, Failure> {
        for id in self.candidates(key, chosen) {
            let found = channels::read(&id).await?.filter(|found| {
                let does = match of_plan {
                    Kind::Category => found.kind == kind::CATEGORY,
                    Kind::Voice => found.kind == kind::VOICE,
                    // Any that takes messages: a channel of announcements does too.
                    _ => found.takes_messages() && !found.is_thread(),
                };
                does && found.guild_id.as_deref() == Some(self.guild_id())
            });
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// The same for a role; gives its identifier. One already there keeps its
    /// permissions.
    pub async fn role(
        &mut self,
        key: &'static str,
        chosen: Option<String>,
        hoist: Option<bool>,
    ) -> Result<String, Failure> {
        for id in self.candidates(key, chosen) {
            if let Some(name) = self.role_name(&id).await? {
                self.write_down(key, &id, &name, false).await;
                return Ok(id);
            }
        }
        let name = self.name_of(key);
        let settings = RoleSettings {
            name: Some(name.clone()),
            hoist,
            ..RoleSettings::default()
        };
        let id = role_changes::create(self.guild_id(), &settings, &self.asked.reason).await?;
        self.write_down(key, &id, &name, true).await;
        Ok(id)
    }

    /// `None` for a role the server doesn't have any more.
    pub async fn role_name(&self, id: &str) -> Result<Option<String>, Failure> {
        let server = server::server(self.guild_id()).await?;
        let mut roles = (*server).iter().flat_map(|server| &server.roles);
        let role = roles.find(|role| role.id == id && id != self.guild_id());
        Ok(role.map(|role| role.name.clone()))
    }

    pub async fn write_down(&mut self, key: &'static str, id: &str, name: &str, created: bool) {
        remember(&self.engine.db, self.guild_id(), key, id).await;
        self.known.insert(key.to_string(), id.to_string());
        self.laid.items.push(Item {
            key,
            id: id.to_string(),
            name: name.to_string(),
            created,
        });
    }
}
