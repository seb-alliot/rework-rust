//! The addresses this crate answers.
use runique::prelude::*;

use super::double_accounts;
use crate::{
    directory::{ghost_members, identities, progression_export, search},
    invites::invitations,
    member_file::{member_profile, moderator_note, sheet_layout},
    verification::{security_verification, verification_sign_in},
};
use base::bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/members/search" => get(search::read), name = "members_search",
        "/api/dashboard/guilds/{guild_id}/members/identities" => get(identities::read), name = "members_identities",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/summary" => get(member_profile::read_summary), name = "member_summary",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/timeline" => get(member_profile::read_timeline), name = "member_timeline",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/link" => post(double_accounts::link_member), name = "member_link",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/link/{target_id}" => delete(double_accounts::unlink_member), name = "member_unlink",
        "/api/dashboard/guilds/{guild_id}/members/{user_id}/note" => patch(moderator_note::write), name = "member_note",
        "/api/dashboard/guilds/{guild_id}/member-case-layout" => get(sheet_layout::read).put(sheet_layout::save_layout), name = "member_sheet_layout",
        "/api/dashboard/guilds/{guild_id}/invitations" => get(invitations::read), name = "invitations",
        "/api/dashboard/guilds/{guild_id}/invitations/suspended-inviters/{user_id}" => delete(invitations::restore_inviter), name = "suspended_inviter",
        "/api/dashboard/guilds/{guild_id}/exports/progression" => get(progression_export::read), name = "progression_export",
        "/api/dashboard/guilds/{guild_id}/linked-accounts" => get(double_accounts::read), name = "linked_accounts",
        "/api/dashboard/guilds/{guild_id}/detections/{user_id}/restore" => post(double_accounts::restore), name = "detection_restore",
        "/api/dashboard/guilds/{guild_id}/ghost-members" => get(ghost_members::read), name = "ghost_members",
        "/api/dashboard/guilds/{guild_id}/ghost-members/config" => patch(ghost_members::configure), name = "ghost_members_config",
        "/api/dashboard/guilds/{guild_id}/ghost-members/recompute" => post(ghost_members::recompute), name = "ghost_members_recompute",
        "/api/dashboard/guilds/{guild_id}/ghost-members/runs" => get(ghost_members::read_runs), name = "ghost_members_runs",
        "/api/dashboard/guilds/{guild_id}/verification" => get(security_verification::read).patch(forward_to_bot), name = "security_verification",
        "/api/verify/{guild_id}/{token}/oauth" => get(verification_sign_in::start), name = "verification_sign_in",
    }
}
