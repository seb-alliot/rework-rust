//! The addresses this crate answers, under `/api/dashboard/guilds/{guild_id}`.
use runique::prelude::*;

use super::{apply, new_channel, new_roles, reading};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/server-template" => get(reading::read), name = "server_template",
        "/api/dashboard/guilds/{guild_id}/server-template/apply" => post(apply::apply), name = "server_template_apply",
        "/api/dashboard/guilds/{guild_id}/server-template/channel" => post(new_channel::send), name = "server_template_channel",
        "/api/dashboard/guilds/{guild_id}/server-template/roles" => post(new_roles::send), name = "server_template_roles",
    }
}
