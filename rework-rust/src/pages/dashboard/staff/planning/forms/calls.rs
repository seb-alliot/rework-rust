//! Who may plan calls.
use runique::prelude::*;

use crate::{address::Address, answer::CallRights};
use tools::forms::form_choices::Choice;

#[derive(Serialize)]
pub struct CallsForm {
    sends: String,
    is_restricted: bool,
    roles: Vec<Pick>,
    members: Vec<Pick>,
}

#[derive(Serialize)]
struct Pick {
    id: String,
    name: String,
    picked: bool,
}

impl CallsForm {
    /// `names`: those of the members who already have the right.
    pub fn of(
        rights: &CallRights,
        roles: Vec<Choice>,
        names: &HashMap<String, String>,
        address: &Address,
    ) -> Self {
        Self {
            sends: address.to("/calls/rights"),
            is_restricted: rights.mode == "RESTRICTED",
            roles: roles
                .into_iter()
                .map(|role| Pick {
                    picked: rights.allowed_role_ids.contains(&role.id),
                    id: role.id,
                    name: role.name,
                })
                .collect(),
            members: rights
                .allowed_user_ids
                .iter()
                .map(|id| Pick {
                    id: id.clone(),
                    name: names.get(id).unwrap_or(id).clone(),
                    picked: true,
                })
                .collect(),
        }
    }
}
