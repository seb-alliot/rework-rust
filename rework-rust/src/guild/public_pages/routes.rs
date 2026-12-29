//! The addresses this crate answers.
use runique::prelude::*;

use super::{embedded_widget, featured_icon, link_previews, theme};

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/dashboard/guilds/{guild_id}/public-theme" => get(theme::read).put(theme::save_theme), name = "public_theme",
        "/api/public/guilds/{guild_id}/theme" => get(theme::read_public), name = "public_pages_look",
        "/api/public/widgets/{guild_id}/embed" => get(embedded_widget::read), name = "embedded_widget",
        "/api/public/stats/icons/{guild_id}" => get(featured_icon::read), name = "featured_server_icon",
        "/api/og/preview" => get(link_previews::read), name = "link_preview",
        "/api/og/oembed" => get(link_previews::read_embedded), name = "link_preview_data",
    }
}
