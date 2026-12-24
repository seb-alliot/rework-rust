//! The roles a page gives to members, and why Discord would refuse one to the
//! bot.
use runique::prelude::*;

use crate::dashboard::shared::{
    forms::form_choices::Choice, page::member_visit::Visit, writing::translated_texts::text,
};
use base::discord::server_content::server;

/// Put before a role the bot can't give, in the lists.
const WARNING: &str = "⚠";

/// What the bot may do with roles, as it answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotRights {
    can_manage_roles: bool,
    top_position: i64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Refusal {
    /// Deleted, or held by an integration.
    Missing,
    NoPermission,
    TooHigh,
}

impl Refusal {
    /// Why the bot won't be able to give the role, for the member to solve it.
    pub fn reason(self) -> String {
        text(match self {
            Self::Missing => "sea_blocked_missing",
            Self::NoPermission => "sea_blocked_no_permission",
            Self::TooHigh => "sea_blocked_too_high",
        })
    }
}

/// Empty when Discord doesn't answer: nothing is then refused.
#[derive(Default)]
pub struct AssignableRoles {
    /// The highest first.
    roles: Vec<Role>,
    bot: Option<BotRights>,
}

struct Role {
    id: String,
    name: String,
    position: i64,
}

impl AssignableRoles {
    pub async fn ask(visit: &Visit) -> Self {
        let Ok(server) = server::server(visit.guild_id()).await else {
            return Self::default();
        };
        let Some(server) = server.as_ref().as_ref() else {
            return Self::default();
        };
        let mut roles: Vec<_> = server
            .roles
            .iter()
            .filter(|role| !server.is_everyone(role) && !role.managed)
            .map(|role| Role {
                id: role.id.clone(),
                name: role.name.clone(),
                position: role.position,
            })
            .collect();
        roles.sort_by_key(|role| std::cmp::Reverse(role.position));
        Self { roles, bot: None }
    }

    /// For a page that only names some of them, each with its id.
    pub fn named(roles: impl IntoIterator<Item = (String, String)>) -> Self {
        let roles = roles
            .into_iter()
            .map(|(id, name)| Role {
                id,
                name,
                position: 0,
            })
            .collect();
        Self { roles, bot: None }
    }

    /// `None` when the bot doesn't know what it may do.
    pub fn given_by(self, bot: Option<BotRights>) -> Self {
        Self { bot, ..self }
    }

    /// Its name, or its id for a role Discord doesn't list.
    pub fn name<'a>(&'a self, id: &'a str) -> &'a str {
        self.role(id).map_or(id, |role| &role.name)
    }

    /// Why the bot won't be able to give the role `id`.
    pub fn refusal(&self, id: &str) -> Option<Refusal> {
        let bot = self.bot.as_ref().filter(|_| !self.roles.is_empty())?;
        match self.role(id) {
            None => Some(Refusal::Missing),
            Some(_) if !bot.can_manage_roles => Some(Refusal::NoPermission),
            Some(role) if role.position >= bot.top_position => Some(Refusal::TooHigh),
            Some(_) => None,
        }
    }

    /// What a form offers, the saved roles that are gone included. Those above
    /// the bot, and those gone, are marked.
    pub fn choices(&self, saved: &[&str]) -> Vec<Choice> {
        let gone = saved.iter().filter(|id| self.role(id).is_none());
        let listed = self.roles.iter().map(|role| role.id.as_str());
        let mut choices: Vec<Choice> = Vec::new();
        for id in listed.chain(gone.copied()) {
            if choices.iter().any(|choice| choice.id == id) {
                continue;
            }
            let name = self.name(id);
            choices.push(Choice {
                id: id.to_owned(),
                name: match self.refusal(id) {
                    Some(Refusal::TooHigh | Refusal::Missing) => format!("{WARNING} @{name}"),
                    _ => format!("@{name}"),
                },
            });
        }
        choices
    }

    /// The refusals the choices above meet, once each.
    pub fn refusals(&self, choices: &[Choice]) -> Vec<Refusal> {
        let met: Vec<_> = choices
            .iter()
            .filter_map(|choice| self.refusal(&choice.id))
            .collect();
        [Refusal::NoPermission, Refusal::TooHigh, Refusal::Missing]
            .into_iter()
            .filter(|refusal| met.contains(refusal))
            .collect()
    }

    fn role(&self, id: &str) -> Option<&Role> {
        self.roles.iter().find(|role| role.id == id)
    }
}
