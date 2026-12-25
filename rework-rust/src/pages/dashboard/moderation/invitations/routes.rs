//! The addresses this crate answers, under `/dashboard/{guild_id}/invitations`.
use runique::prelude::*;

use super::{change_inviter, change_link, invitations, suspend_inviter};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/invitations" => page(invitations), name = "server_invitations",
        "/dashboard/{guild_id}/invitations/{tab}" => page(invitations), name = "server_invitations_tab",
        "/dashboard/{guild_id}/invitations/links/{code}/{change}" => post(change_link), name = "server_invitation_change",
        "/dashboard/{guild_id}/invitations/inviters/suspend" => post(suspend_inviter), name = "server_inviter_suspension",
        "/dashboard/{guild_id}/invitations/inviters/{user_id}/{change}" => post(change_inviter), name = "server_inviter_change",
    }
}
