//! The addresses this crate answers.
use runique::prelude::*;

use crate::{achievements, broadcast, broadcast_media, feature_pages};
use base_bot::relay::forward_to_bot;

pub fn routes() -> Routes {
    urlpatterns! {
        "/api/admin/broadcast/emojis" => get(broadcast::read_emojis), name = "broadcast_emojis",
        "/api/admin/broadcast/media" => get(broadcast::media::read).post(broadcast::media::add), name = "broadcast_pictures",
        "/api/admin/broadcast/media/{media_id}" => delete(broadcast::media::remove), name = "broadcast_picture",
        "/api/admin/broadcast/templates" => get(broadcast::templates::read).post(broadcast::templates::add), name = "broadcast_templates",
        "/api/admin/broadcast/templates/{template_id}" => delete(broadcast::templates::remove), name = "broadcast_template",
        // `broadcast/channels` and `broadcast/source`, which the bot answers, have
        // the shape of an announcement's address.
        "/api/admin/broadcast/{announcement_id}" => get(forward_to_bot).put(forward_to_bot).delete(broadcast::remove), name = "broadcast_announcement",
        "/api/admin/broadcast/{announcement_id}/deliveries" => get(broadcast::read_deliveries), name = "broadcast_deliveries",
        "/api/admin/broadcast/{announcement_id}/cancel" => post(broadcast::cancel), name = "broadcast_cancel",
        // Listing who holds one and giving one show Discord's profiles.
        "/api/admin/achievements/grants/{achievement_id}/{user_id}" => delete(achievements::take_back), name = "manual_achievement_grant",
        "/api/admin/feature-pages" => get(feature_pages::read).post(feature_pages::add), name = "feature_pages",
        "/api/admin/feature-pages/import" => post(feature_pages::import), name = "feature_pages_import",
        "/api/admin/feature-pages/{page_id}" => put(feature_pages::edit).delete(feature_pages::remove), name = "feature_page",
        "/api/public/feature-pages" => get(feature_pages::read_published), name = "published_feature_pages",
        "/api/public/broadcast-media/{token}" => get(broadcast_media::read), name = "broadcast_media",
    }
}
