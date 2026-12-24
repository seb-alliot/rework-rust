//! The four tabs of `Invitations.svelte`: the links, their provenances, the
//! best inviters and the suspended ones.
mod figures;
mod inviters;
mod invites_tab;
mod sources_tab;

pub use figures::{Figures, counted, figures, optional_percent};
pub use inviters::{Inviter, Suspended, suspended, top_inviters};
pub use invites_tab::{InvitesTab, Where, invites_tab};
pub use sources_tab::{SourcesTab, sources, sources_tab};

// ── The figures above the tabs ──────────────────────────────────────────────

// ── Invitations ─────────────────────────────────────────────────────────────

// ── Provenances ─────────────────────────────────────────────────────────────

// ── The best inviters ───────────────────────────────────────────────────────

// ── Suspensions ─────────────────────────────────────────────────────────────
