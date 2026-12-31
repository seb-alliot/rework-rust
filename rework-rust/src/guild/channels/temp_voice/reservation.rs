//! Reserving a channel: for which roles, and what becomes of those already there.
use crate::{names::named, presentation::WithoutRole};
use entities_channels::temp_voice_mod_permissions_config::Model;

/// A menu of Discord holds no more.
const MOST_ROLES: usize = 25;

named! {
    /// What the server decided for those already there without the role.
    #[derive(Default)]
    Overflow {
        /// The owner is asked. Also for a value nobody knows: a damaged setting never
        /// throws anyone out.
        #[default]
        Ask = "ASK",
        Stay = "NOTHING",
        Move = "MOVE",
        Disconnect = "DISCONNECT",
    }
}

#[derive(Clone, Default)]
pub struct Reservation {
    /// None for any role of the server.
    pub role_ids: Vec<String>,
    pub overflow: Overflow,
    /// Where those already there are moved.
    pub fallback_channel_id: Option<String>,
}

/// What becomes of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverflowPlan {
    /// Nobody to move, or nobody is to be.
    Nothing,
    Ask {
        fallback_channel_id: Option<String>,
    },
    MoveTo(String),
    Disconnect {
        /// They were to be moved, with nowhere to go: they leave all the same, and it is
        /// said.
        for_want_of_channel: bool,
    },
}

impl Reservation {
    pub(crate) fn of(saved: &Model) -> Self {
        let mut role_ids: Vec<String> = Vec::new();
        for id in saved.reservable_role_ids.iter().flatten() {
            if !id.is_empty() && !role_ids.contains(id) {
                role_ids.push(id.clone());
            }
        }
        role_ids.truncate(MOST_ROLES);
        let fallback = saved.reservation_fallback_channel_id.clone();
        Self {
            role_ids,
            overflow: Overflow::named(&saved.reservation_overflow).unwrap_or_default(),
            fallback_channel_id: fallback.filter(|id| !id.is_empty()),
        }
    }

    /// `without_role` are those [`without_role`] finds: with none, nobody is asked anything.
    pub fn overflow_plan(&self, without_role: &[String]) -> OverflowPlan {
        if without_role.is_empty() {
            return OverflowPlan::Nothing;
        }
        let fallback = self.fallback_channel_id.clone();
        match (self.overflow, fallback) {
            (Overflow::Stay, _) => OverflowPlan::Nothing,
            (Overflow::Ask, fallback_channel_id) => OverflowPlan::Ask {
                fallback_channel_id,
            },
            (Overflow::Move, Some(channel_id)) => OverflowPlan::MoveTo(channel_id),
            (Overflow::Move, None) => OverflowPlan::Disconnect {
                for_want_of_channel: true,
            },
            (Overflow::Disconnect, _) => OverflowPlan::Disconnect {
                for_want_of_channel: false,
            },
        }
    }

    /// What the button offers to who clicks it and has the roles `own_role_ids`.
    pub fn offer(&self, own_role_ids: &[String], without_role: WithoutRole) -> Offer {
        if self.role_ids.is_empty() {
            return Offer::AnyRole;
        }
        // In the order of the settings: the menu is the same whatever Discord's.
        let held = self.role_ids.iter().filter(|id| own_role_ids.contains(id));
        let mut held: Vec<String> = held.cloned().collect();
        match (held.len(), without_role) {
            (0, WithoutRole::AnyRole) => Offer::AnyRole,
            (0, WithoutRole::Members) => Offer::Members,
            (0, WithoutRole::Nothing) => Offer::Nothing,
            (1, _) => Offer::Role(held.remove(0)),
            _ => Offer::OneOf(held),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// The only one they have: nothing to choose.
    Role(String),
    OneOf(Vec<String>),
    Members,
    AnyRole,
    Nothing,
}

/// Someone in voice.
pub struct Present<'a> {
    pub id: &'a str,
    pub is_bot: bool,
    pub role_ids: &'a [String],
}

/// Those there without the role the channel is reserved for. Neither its owner, whom
/// reserving can't throw out, nor the bots.
pub fn without_role(present: &[Present<'_>], role_id: &str, owner_id: &str) -> Vec<String> {
    let concerned = present.iter().filter(|member| {
        !member.is_bot
            && member.id != owner_id
            && !member.role_ids.iter().any(|held| held == role_id)
    });
    concerned.map(|member| member.id.to_string()).collect()
}
