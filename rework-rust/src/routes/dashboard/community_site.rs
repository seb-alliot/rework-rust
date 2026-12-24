//! The website of the server.
use super::page;
use crate::pages::dashboard::community;
use runique::prelude::*;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/site" => page(community::site::site), name = "server_site",
        "/dashboard/{guild_id}/site/edit/{page_id}" => page(community::site::page_editor::page_editor), name = "server_site_page_editor",
        "/dashboard/{guild_id}/site/{tab}" => page(community::site::site), name = "server_site_tab",
        "/dashboard/{guild_id}/site/agent/{deed}" => post(community::site::change_agent), name = "server_site_agent",
        "/dashboard/{guild_id}/site/auto/run/{deed}" => post(community::site::run_automatic), name = "server_site_auto_run",
        "/dashboard/{guild_id}/site/auto/save" => post(community::site::save_automatic), name = "server_site_auto_save",
        "/dashboard/{guild_id}/site/comments/{comment_id}/{deed}" => post(community::site::change_comment), name = "server_site_comment",
        "/dashboard/{guild_id}/site/forum/categories/add" => post(community::site::add_category), name = "server_site_category_add",
        "/dashboard/{guild_id}/site/forum/categories/order" => post(community::site::order_categories), name = "server_site_category_order",
        "/dashboard/{guild_id}/site/forum/categories/{category_id}/change" => post(community::site::change_category), name = "server_site_category_change",
        "/dashboard/{guild_id}/site/forum/categories/{category_id}/{deed}" => post(community::site::settle_category), name = "server_site_category_settle",
        "/dashboard/{guild_id}/site/forum/posts/{post_id}/delete" => post(community::site::delete_post), name = "server_site_post_delete",
        "/dashboard/{guild_id}/site/forum/topics/{topic_id}/{deed}" => post(community::site::change_topic), name = "server_site_topic",
        "/dashboard/{guild_id}/site/images/{image_id}/delete" => post(community::site::delete_image), name = "server_site_image_delete",
        "/dashboard/{guild_id}/site/instant" => post(community::site::compose), name = "server_site_compose",
        "/dashboard/{guild_id}/site/look/save" => post(community::site::save_look), name = "server_site_look_save",
        "/dashboard/{guild_id}/site/menu/entry" => page(community::site::new_menu_entry), name = "server_site_menu_entry",
        "/dashboard/{guild_id}/site/menu/save" => post(community::site::save_menu), name = "server_site_menu_save",
        "/dashboard/{guild_id}/site/new" => post(community::site::create), name = "server_site_create",
        "/dashboard/{guild_id}/site/pages/add" => post(community::site::add_page), name = "server_site_page_add",
        "/dashboard/{guild_id}/site/pages/order/{kind}" => post(community::site::order_pages), name = "server_site_page_order",
        "/dashboard/{guild_id}/site/pages/{page_id}/{deed}" => post(community::site::change_page), name = "server_site_page_change",
        "/dashboard/{guild_id}/site/profile" => post(community::site::save_profile), name = "server_site_profile",
        "/dashboard/{guild_id}/site/settings/save" => post(community::site::save_settings), name = "server_site_settings_save",
        "/dashboard/{guild_id}/site/state/{deed}" => post(community::site::change_state), name = "server_site_state",
        "/dashboard/{guild_id}/site/templates/applied/{deed}" => post(community::site::settle_template), name = "server_site_template_applied",
        "/dashboard/{guild_id}/site/templates/share" => post(community::site::share_template), name = "server_site_template_share",
        "/dashboard/{guild_id}/site/templates/{template_id}/{deed}" => post(community::site::change_template), name = "server_site_template",
        "/dashboard/{guild_id}/site/votes/add" => post(community::site::add_vote_site), name = "server_site_vote_add",
        "/dashboard/{guild_id}/site/votes/order" => post(community::site::order_vote_sites), name = "server_site_vote_order",
        "/dashboard/{guild_id}/site/votes/{vote_id}/change" => post(community::site::change_vote_site), name = "server_site_vote_change",
        "/dashboard/{guild_id}/site/votes/{vote_id}/{deed}" => post(community::site::settle_vote_site), name = "server_site_vote_settle",
    }
}
