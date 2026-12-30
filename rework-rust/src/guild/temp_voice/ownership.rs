//! What becomes of a channel its owner leaves.
use crate::names::named;
use entities_channels::temp_voice_mod_permissions_config::Model;

/// How long the owner may be waited for, in seconds.
const SHORTEST_WAIT: i32 = 10;
const LONGEST_WAIT: i32 = 300;

named! {
    /// Who may take over a channel without an owner. The staff always may.
    #[derive(Default)]
    ClaimedBy {
        /// Whoever is in voice.
        #[default]
        Present = "present",
        Staff = "moderators",
    }
}

#[derive(Clone, Copy)]
pub struct Ownership {
    /// Whether the owner who leaves is asked in private who comes next.
    pub asks_owner: bool,
    /// How long their answer is waited for, in seconds. Only it and the staff change the
    /// owner meanwhile.
    pub wait: u32,
    /// Whether a message lets the others claim the channel, without an answer.
    pub offers_claim: bool,
    pub claimed_by: ClaimedBy,
    /// Whether the staff may undo a claim.
    pub staff_may_undo: bool,
    /// Whether a channel goes once empty. Else it stays, and the first who enters may
    /// claim it.
    pub removes_empty: bool,
}

impl Default for Ownership {
    fn default() -> Self {
        Self {
            asks_owner: true,
            wait: 30,
            offers_claim: true,
            claimed_by: ClaimedBy::Present,
            staff_may_undo: true,
            removes_empty: true,
        }
    }
}

impl Ownership {
    pub(crate) fn of(saved: &Model) -> Self {
        let wait = saved.handover_delay_seconds;
        Self {
            asks_owner: saved.handover_dm_enabled,
            wait: wait.clamp(SHORTEST_WAIT, LONGEST_WAIT).unsigned_abs(),
            offers_claim: saved.claim_embed_enabled,
            claimed_by: ClaimedBy::named(&saved.claim_who).unwrap_or_default(),
            staff_may_undo: saved.moderator_claim_override,
            removes_empty: saved.delete_when_empty,
        }
    }
}
