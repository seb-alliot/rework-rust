//! The addresses this crate answers.
use runique::prelude::*;

use crate::{achievements, broadcast, feature_pages, feedback};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/admin/feedback" => page(feedback::feedback), name = "administration_feedback_page",
        "/admin/achievements" => page(achievements::achievements), name = "administration_achievements_page",
        "/admin/broadcast" => page(broadcast::broadcast), name = "administration_broadcast_page",
        "/admin/feature-pages" => page(feature_pages::feature_pages), name = "administration_feature_pages_page",
    }
}
