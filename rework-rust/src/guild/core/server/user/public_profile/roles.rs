//! The roles a profile names, as the server holds them now.
use runique::prelude::*;

use base_discord::server_content::server::{Role, Server};

#[derive(Clone, Copy, Serialize)]
pub struct ShownRole<'a> {
    id: &'a str,
    name: &'a str,
}

/// A role as it was when the answer was made.
pub struct NamedRole {
    id: String,
    pub name: String,
}

impl<'a> From<&'a NamedRole> for ShownRole<'a> {
    fn from(role: &'a NamedRole) -> Self {
        Self {
            id: &role.id,
            name: &role.name,
        }
    }
}

/// The roles `kept` names, by their identifier or their name, the highest first.
pub fn roles_of(server: &Server, kept: &[String]) -> Vec<NamedRole> {
    let mut roles: Vec<&Role> = kept
        .iter()
        .filter_map(|kept| {
            let by_id = server.roles.iter().find(|role| role.id == *kept);
            by_id.or_else(|| server.roles.iter().find(|role| role.name == *kept))
        })
        .filter(|role| !server.is_everyone(role))
        .collect();
    roles.sort_by(|one, other| {
        let by_height = other.position.cmp(&one.position);
        by_height.then_with(|| one.id.cmp(&other.id))
    });
    roles
        .into_iter()
        .map(|role| NamedRole {
            id: role.id.clone(),
            name: role.name.clone(),
        })
        .collect()
}

/// The role to show alone: the highest that isn't a mere separator.
pub fn main_role(roles: &[NamedRole]) -> Option<&NamedRole> {
    let is_a_name = |role: &&NamedRole| role.name.chars().any(|one| one.is_ascii_alphanumeric());
    roles.iter().find(is_a_name).or_else(|| roles.first())
}
