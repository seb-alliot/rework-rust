//! Who may plan calls.
use runique::prelude::*;

use crate::{address::Address, answer::CallRights};
use named_members::Identity;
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
    /// `members`: those who already have the right.
    pub fn of(
        rights: CallRights,
        roles: Vec<Choice>,
        members: &HashMap<String, Identity>,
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
                .into_iter()
                .map(|id| Pick {
                    name: members
                        .get(&id)
                        .map_or_else(|| id.clone(), |member| member.display_name.clone()),
                    id,
                    picked: true,
                })
                .collect(),
        }
    }
}
