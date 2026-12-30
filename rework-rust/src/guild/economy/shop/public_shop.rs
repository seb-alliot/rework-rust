//! `GET /api/public/shop/{guild_id}`: the shop of a server as its page on the web
//! shows it to anyone.
use runique::{
    prelude::*,
    translation::{current_lang, t},
};

use super::offers::on_sale;
use base_discord::server_content::server;
use base_discord_people::identities::still_icon_of;
use base_web::{request::GuildInPath, response::Failure};
use entities_games::{economy_config, shop_offer as offer, shop_settings};
use entities_servers::guild;
use guild_core::network::data_server_of;

const ICON_SIZE: u16 = 128;
const USUAL_ACCENT: &str = "#818cf8";
const USUAL_CURRENCY: (&str, &str) = ("KotboCoins", "🪙");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShopAnswer<'a> {
    guild_id: &'a str,
    guild_name: &'a str,
    icon_url: Option<String>,
    enabled: bool,
    branding: Branding<'a>,
    currency: Currency<'a>,
    offers: Vec<OfferOnSale<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Branding<'a> {
    title: String,
    description: &'a str,
    accent_color: &'a str,
    banner_url: Option<&'a str>,
    custom_css: &'a str,
}

#[derive(Serialize)]
struct Currency<'a> {
    name: &'a str,
    emoji: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OfferOnSale<'a> {
    id: &'a str,
    name: &'a str,
    description: &'a str,
    kind: &'static str,
    price: i32,
    duration_days: Option<i32>,
    stock: Option<i32>,
}

impl<'a> OfferOnSale<'a> {
    fn of(offer: &'a offer::Model) -> Self {
        Self {
            id: &offer.id,
            name: &offer.name,
            description: &offer.description,
            kind: offer.kind.db_value(),
            price: offer.price,
            duration_days: offer.duration_days,
            stock: offer.stock,
        }
    }
}

/// What was written of the shop; nothing for an empty text.
fn written(text: Option<&String>) -> Option<&str> {
    text.map(String::as_str).filter(|text| !text.is_empty())
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let guild_id =
        guild_id.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.ticket_server_invalid"))?;
    let db = &engine.db;
    // Read first: `data_server` keeps every id it is asked, and anyone may send any.
    let servers = search!(guild::Entity => Id eq guild_id.as_str())
        .count(db)
        .await?;
    if servers == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "shop.server_not_found"));
    }
    let data_id = data_server_of(db, &guild_id, shop_settings::Entity).await;

    let settings = search!(shop_settings::Entity => GuildId eq data_id.as_str()).first(db);
    let currency = economy_config::Entity::find_by_id(data_id.as_str())
        .select_only()
        .columns([
            economy_config::Column::CurrencyName,
            economy_config::Column::CurrencyEmoji,
        ])
        .into_tuple::<(String, String)>()
        .one(db);
    let (settings, currency) = tokio::try_join!(settings, currency)?;
    let is_open = settings
        .as_ref()
        .is_some_and(|settings| settings.enabled && settings.web_shop_enabled);
    let offers = if is_open {
        on_sale(db, &data_id).await?
    } else {
        Vec::new()
    };

    // Discord out of reach only costs the name and the icon.
    let known = server::server(&guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let unnamed = current_lang().get("bot.x2_ih_verif_server_fallback");
    let guild_name = known.map_or(&*unnamed, |server| server.name.as_str());
    let of_settings = |column: fn(&shop_settings::Model) -> &Option<String>| {
        settings
            .as_ref()
            .and_then(|settings| written(column(settings).as_ref()))
    };
    let title = of_settings(|settings| &settings.web_shop_title).map_or_else(
        || {
            current_lang()
                .get("bot.public_shop_default_title")
                .replace("{server}", guild_name)
        },
        str::to_string,
    );
    let (name, emoji) = currency.as_ref().map_or(USUAL_CURRENCY, |(name, emoji)| {
        (name.as_str(), emoji.as_str())
    });
    Ok(Json(ShopAnswer {
        guild_id: &guild_id,
        guild_name,
        icon_url: known.and_then(|server| still_icon_of(server, ICON_SIZE, "png")),
        enabled: is_open,
        branding: Branding {
            title,
            description: of_settings(|settings| &settings.web_shop_description).unwrap_or_default(),
            accent_color: of_settings(|settings| &settings.web_shop_accent_color)
                .unwrap_or(USUAL_ACCENT),
            banner_url: of_settings(|settings| &settings.web_shop_banner_url),
            custom_css: of_settings(|settings| &settings.web_shop_custom_css).unwrap_or_default(),
        },
        currency: Currency { name, emoji },
        offers: offers.iter().map(OfferOnSale::of).collect(),
    })
    .into_response())
}
