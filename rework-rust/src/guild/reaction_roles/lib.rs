//! `/api/dashboard/guilds/{guild_id}/reaction-roles`: the messages whose
//! buttons give roles. The clicks are answered in `discord_reaction_roles`.
pub mod counts;
pub mod formulaires;
pub mod menu_buttons;
pub mod menus;
mod message;
mod new_roles;
pub mod presets;
mod routes;
mod sent_menu;
pub mod writes;

pub use message::copy_of;
pub use routes::routes;
use runique::{prelude::*, translation::t};

use base_web::response::Failure;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
};

/// The module, and its section.
const REACTION_ROLES: &str = "reaction_roles";

/// Refuses who may not change the menus. They are the server's own, even inside a
/// network.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, REACTION_ROLES)
        .await?
        .rights(REACTION_ROLES);
    let may = match doing {
        Doing::Reading => rights.can_view,
        Doing::Writing => rights.can_configure,
        Doing::Removing => rights.can_delete,
    };
    if may || member.access.can_manage_settings() {
        return Ok(());
    }
    Err(match doing {
        Doing::Reading => sections::closed(REACTION_ROLES),
        Doing::Writing | Doing::Removing => sections::admins_only(),
    })
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}
