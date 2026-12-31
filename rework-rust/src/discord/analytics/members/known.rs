//! What each member was before the change Discord tells of: it only says what they are now.
use std::sync::{PoisonError, RwLock, RwLockWriteGuard};

use runique::prelude::{HashMap, LazyLock};
use twilight_model::id::{Id, marker::RoleMarker};

/// Past it, all are forgotten rather than kept without end.
const MOST_KEPT: usize = 200_000;

pub struct Known {
    pub roles: Box<[u64]>,
    /// Hasn't passed the screening of the server yet.
    pub is_pending: bool,
}

impl Known {
    fn new(roles: &[Id<RoleMarker>], is_pending: bool) -> Self {
        Self {
            roles: roles.iter().map(|id| id.get()).collect(),
            is_pending,
        }
    }
}

/// By server and member.
type Members = HashMap<(u64, u64), Known>;

static MEMBERS: LazyLock<RwLock<Members>> = LazyLock::new(RwLock::default);

fn to_change() -> RwLockWriteGuard<'static, Members> {
    let mut members = MEMBERS.write().unwrap_or_else(PoisonError::into_inner);
    if members.len() >= MOST_KEPT {
        members.clear();
    }
    members
}

/// Keeps the roles of a member who does something, unless they are known: `change` then
/// follows them, and this event may be older. Who does something has passed the screening.
pub fn meet(guild: u64, member: u64, roles: &[Id<RoleMarker>]) {
    let key = (guild, member);
    let is_known = {
        let members = MEMBERS.read().unwrap_or_else(PoisonError::into_inner);
        members.contains_key(&key)
    };
    if !is_known {
        to_change().insert(key, Known::new(roles, false));
    }
}

/// Keeps what the member is now, and gives what they were; `None` when nobody knows.
pub fn change(
    guild: u64,
    member: u64,
    roles: &[Id<RoleMarker>],
    is_pending: bool,
) -> Option<Known> {
    to_change().insert((guild, member), Known::new(roles, is_pending))
}

pub fn forget(guild: u64, member: u64) {
    let mut members = MEMBERS.write().unwrap_or_else(PoisonError::into_inner);
    members.remove(&(guild, member));
}
