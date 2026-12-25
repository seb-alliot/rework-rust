//! The kinds of silent members.

/// The statuses, in the order of the tiles: their names, their colour and
/// their icon.
pub(super) static STATUSES: [Status; 4] = [
    Status {
        id: "ACTIVE",
        label: "ghost_status_active",
        description: "ghost_status_active_desc",
        color: "#10b981",
        icon: "message-circle",
    },
    Status {
        id: "SPECTATOR",
        label: "ghost_status_spectator",
        description: "ghost_status_spectator_desc",
        color: "#6366f1",
        icon: "eye",
    },
    Status {
        id: "INACTIVE",
        label: "ghost_status_inactive",
        description: "ghost_status_inactive_desc",
        color: "#f97316",
        icon: "ghost",
    },
    Status {
        id: "NEW",
        label: "ghost_status_new",
        description: "ghost_status_new_desc",
        color: "#a855f7",
        icon: "sparkles",
    },
];

/// The statuses a cleanup may aim at.
pub(super) const PRUNABLE: [usize; 2] = [2, 1];

pub(super) struct Status {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) description: &'static str,
    pub(super) color: &'static str,
    pub(super) icon: &'static str,
}
