//! The channels and the roles planned, against those that exist.
use runique::prelude::*;

use super::{
    bot_answers::{Answer, Inventory, Planned},
    modules::WIRINGS,
};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

#[derive(Clone, Serialize)]
pub(super) struct Category {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) channels: Vec<Row>,
}

/// A role or a channel.
#[derive(Clone, Serialize)]
pub(super) struct Row {
    pub(super) key: String,
    pub(super) name: String,
    icon: &'static str,
    pub(super) kind: String,
    wiring: Option<String>,
    is_required: bool,
    /// Who sees it and writes there, when it is worth saying.
    access: Option<Access>,
    /// The same without the role of the members, which closes nothing then.
    open_access: Option<Access>,
    /// Kotbo made it.
    is_traced: bool,
    adopts: String,
    creates: String,
}

#[derive(Clone, Serialize)]
pub(super) struct Access {
    pub(super) icon: &'static str,
    pub(super) title: String,
}

/// What the server has that can be used in place of a new element.
#[derive(Serialize)]
pub(super) struct Existing {
    pub(super) kind: &'static str,
    options: Vec<ExistingOption>,
}

#[derive(Serialize)]
struct ExistingOption {
    id: String,
    label: String,
}

impl Row {
    pub(super) fn of(item: &Planned, answer: &Answer) -> Self {
        let is_role = item.kind == "role";
        let name = if is_role {
            format!("@{}", item.name)
        } else {
            item.name.clone()
        };
        let wiring = item.wiring.as_deref();
        // Without the role of the members, nothing is closed to anyone.
        let audience = match item.audience.as_str() {
            "member" => "everyone",
            audience => audience,
        };
        Self {
            key: item.key.clone(),
            icon: match item.kind.as_str() {
                "voice" => "mic",
                "role" => "shield",
                "category" => "chevron-down",
                _ => "hash",
            },
            kind: item.kind.clone(),
            wiring: wiring
                .filter(|wiring| WIRINGS.contains(wiring))
                .map(|wiring| text(&format!("st_wiring_{wiring}"))),
            is_required: item.required,
            access: (!is_role)
                .then(|| item.access_for(&item.audience))
                .flatten(),
            open_access: (!is_role).then(|| item.access_for(audience)).flatten(),
            is_traced: answer
                .matches
                .get(&item.key)
                .is_some_and(|found| found.source == "ref"),
            adopts: text_with("stp_adopt_for", &[("name", &item.name)]),
            creates: text_with("stp_adopt_create", &[("name", &name)]),
            name,
        }
    }
}

impl Existing {
    pub(super) fn all(inventory: &Inventory) -> Vec<Self> {
        let option = |id: &str, name: &str| ExistingOption {
            id: id.to_string(),
            label: text_with("stp_adopt_use", &[("name", name)]),
        };
        let channels = |kind: &'static str| Self {
            kind,
            options: inventory
                .channels
                .iter()
                .filter(|channel| channel.kind == kind)
                .map(|channel| option(&channel.id, &channel.name))
                .collect(),
        };
        vec![
            channels("text"),
            channels("voice"),
            Self {
                kind: "role",
                options: inventory
                    .roles
                    .iter()
                    .filter(|role| role.assignable)
                    .map(|role| option(&role.id, &format!("@{}", role.name)))
                    .collect(),
            },
        ]
    }
}
