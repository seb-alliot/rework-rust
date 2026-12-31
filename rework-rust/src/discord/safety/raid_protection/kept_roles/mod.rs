//! The roles of who leaves, kept and given back when they return.
// Bot: rolePersistenceService.ts.
mod given_back;
mod old_ones;
mod staff;
mod taken_down;

pub use given_back::give_back;
pub use old_ones::forget_old_ones;
pub use taken_down::keep;

use base_discord::server_content::server::{Role, Server};
use entities_protection::raid_protection_config::Model;

/// Whether the server wants this role given back: those it lists, or all but them. Never one
/// given by Discord itself, nor that of the quarantine, which has its own end.
fn is_kept(settings: &Model, server: &Server, role: &Role) -> bool {
    const ONLY_LISTED: &str = "LIST";

    let listed = settings
        .role_persist_role_ids
        .as_deref()
        .unwrap_or_default();
    let is_listed = listed.contains(&role.id);
    let is_wanted = is_listed == (settings.role_persist_mode == ONLY_LISTED);
    let is_by_hand = !role.managed && !server.is_everyone(role);
    is_wanted && is_by_hand && settings.jail_role_id.as_deref() != Some(role.id.as_str())
}
