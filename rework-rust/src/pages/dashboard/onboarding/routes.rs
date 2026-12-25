//! The addresses this crate answers, under `/dashboard/{guild_id}/onboarding/preview`.
use runique::prelude::*;

use super::{finish_later, onboarding, save_language, save_timezone, take_over};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/onboarding/preview" => page(onboarding), name = "server_onboarding_page",
        "/dashboard/{guild_id}/onboarding/preview/defer" => post(finish_later), name = "server_onboarding_defer",
        "/dashboard/{guild_id}/onboarding/preview/language" => post(save_language), name = "server_onboarding_language",
        "/dashboard/{guild_id}/onboarding/preview/migration" => post(take_over), name = "server_onboarding_migration",
        "/dashboard/{guild_id}/onboarding/preview/timezone" => post(save_timezone), name = "server_onboarding_timezone",
    }
}
