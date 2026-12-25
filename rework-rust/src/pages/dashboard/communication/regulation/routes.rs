//! The addresses this crate answers, under `/dashboard/{guild_id}/regulation`.
use runique::prelude::*;

use super::{
    add_article, change_article, check_identity, choose_channel, choose_role, deploy_identity,
    order_articles, publish, regulation, save_article, save_captcha, switch_acceptance,
};
use dashboard_frame::not_found::page;

pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard/{guild_id}/regulation" => page(regulation), name = "server_regulation",
        "/dashboard/{guild_id}/regulation/{tab}" => page(regulation), name = "server_regulation_tab",
        "/dashboard/{guild_id}/regulation/publication/channel" => post(choose_channel), name = "server_regulation_channel",
        "/dashboard/{guild_id}/regulation/publication/publish" => post(publish), name = "server_regulation_publish",
        "/dashboard/{guild_id}/regulation/articles/new" => post(add_article), name = "server_regulation_add_article",
        "/dashboard/{guild_id}/regulation/articles/order" => post(order_articles), name = "server_regulation_order_articles",
        "/dashboard/{guild_id}/regulation/articles/{article_id}" => post(save_article), name = "server_regulation_save_article",
        "/dashboard/{guild_id}/regulation/articles/{article_id}/{deed}" => post(change_article), name = "server_regulation_change_article",
        "/dashboard/{guild_id}/regulation/verification/acceptance" => post(choose_role), name = "server_regulation_role",
        "/dashboard/{guild_id}/regulation/verification/acceptance/{state}" => post(switch_acceptance), name = "server_regulation_acceptance",
        "/dashboard/{guild_id}/regulation/verification/captcha" => post(save_captcha), name = "server_regulation_captcha",
        "/dashboard/{guild_id}/regulation/verification/identity" => post(check_identity), name = "server_regulation_identity",
        "/dashboard/{guild_id}/regulation/verification/identity/deploy" => post(deploy_identity), name = "server_regulation_identity_deploy",
    }
}
