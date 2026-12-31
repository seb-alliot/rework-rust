//! `/boutique/{guild_id}`: a server's shop, open to everybody.
mod routes;

pub use routes::routes;
use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::{
        AEngine, Deserialize, Extension, IntoResponse, Path, Response, Serialize, StatusCode,
        tracing,
    },
    translation::{current_lang, t},
};

use base_web::request::GuildInPath;
use base_writing::format::grouped_number;
use frontend::link_preview;
use guild_economy::shop::public_shop;
use tools::answers::route_answers::read_answer_or_why;

const TEMPLATE: &str = "pages/shop.html";
const DEFAULT_ACCENT: &str = "#818cf8";
/// How long a subscription without a duration runs, in days.
const DEFAULT_PERIOD: i64 = 30;

/// The shop as `public_shop` tells it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shop {
    icon_url: Option<String>,
    enabled: bool,
    branding: Branding,
    currency: Currency,
    offers: Vec<Offer>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Branding {
    title: String,
    description: String,
    accent_color: String,
    banner_url: Option<String>,
    custom_css: String,
}

#[derive(Deserialize)]
struct Currency {
    name: String,
    emoji: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    name: String,
    description: Option<String>,
    kind: String,
    price: i64,
    duration_days: Option<i64>,
    /// `None`: as many as asked.
    stock: Option<i64>,
}

/// What `pages/shop.html` shows.
#[derive(Serialize)]
struct ShopPage {
    title: String,
    description: String,
    icon_url: Option<String>,
    banner_url: Option<String>,
    accent_color: String,
    custom_css: String,
    /// Shown instead of the shop.
    notice: Option<Notice>,
    offers: Vec<OfferCard>,
    catalog_title: String,
    empty_text: String,
}

#[derive(Serialize)]
struct Notice {
    level: &'static str,
    text: String,
}

/// What the component `offer_card` shows.
#[derive(Serialize)]
struct OfferCard {
    name: String,
    description: Option<String>,
    kind: String,
    price: String,
    /// On a subscription, what the price is for.
    period: Option<String>,
    stock: Option<String>,
    sold_out: bool,
    where_to_buy: String,
}

pub async fn shop_page(
    Path(path): Path<GuildInPath>,
    Extension(engine): Extension<AEngine>,
    request: Request,
) -> Response {
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
    let is_named = path.guild_id.is_some();
    let shop = if is_named {
        read_answer_or_why::<Shop>(public_shop::read(Extension(engine), Path(path)))
            .await
            .map_err(|refusal| refusal.status)
    } else {
        Err(StatusCode::NOT_FOUND)
    };
    let shown = match shop {
        Ok(shop) => ShopPage::of(shop),
        // Said in the page, with a 200 as before: Runique writes its own page
        // over a 404.
        Err(StatusCode::NOT_FOUND) => ShopPage::refused("danger", "shop.server_not_found"),
        Err(status) => {
            tracing::warn!(%status, "boutique illisible");
            ShopPage::refused("danger", "shop.load_failed")
        }
    };

    let mut page = match Page::from_request(request, &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    page.context.insert("shop", &shown);
    dashboard_frame::track_errors(&mut page);
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}

impl ShopPage {
    fn of(shop: Shop) -> Self {
        if !shop.enabled {
            return Self::refused("warning", "shop.disabled");
        }
        let Shop {
            icon_url,
            branding,
            currency,
            offers,
            ..
        } = shop;
        Self {
            title: branding.title,
            description: branding.description,
            icon_url,
            banner_url: branding.banner_url,
            accent_color: color_or_default(branding.accent_color),
            // Without any `<`, it can't close its `<style>` tag.
            custom_css: branding.custom_css.replace('<', ""),
            notice: None,
            offers: offers
                .into_iter()
                .map(|offer| OfferCard::of(offer, &currency))
                .collect(),
            catalog_title: t("shop.catalog").into_owned(),
            empty_text: t("shop.empty").into_owned(),
        }
    }

    /// The page that only says why there is no shop: the text at `key`.
    fn refused(level: &'static str, key: &str) -> Self {
        Self {
            title: t("shop.default_title").into_owned(),
            description: String::new(),
            icon_url: None,
            banner_url: None,
            accent_color: DEFAULT_ACCENT.to_string(),
            custom_css: String::new(),
            notice: Some(Notice {
                level,
                text: t(key).into_owned(),
            }),
            offers: Vec::new(),
            catalog_title: String::new(),
            empty_text: String::new(),
        }
    }
}

impl OfferCard {
    fn of(offer: Offer, currency: &Currency) -> Self {
        let price = grouped_number(offer.price, current_lang().code());
        let days = offer.duration_days.unwrap_or(DEFAULT_PERIOD);
        Self {
            period: (offer.kind == "SUBSCRIPTION")
                .then(|| t("shop.per_days").replace("{days}", &days.to_string())),
            stock: offer.stock.map(|left| match left {
                0 => t("shop.sold_out").into_owned(),
                _ => t("shop.stock").replace("{count}", &left.to_string()),
            }),
            sold_out: offer.stock == Some(0),
            price: format!("{price} {} {}", currency.emoji, currency.name),
            kind: kind_label(offer.kind),
            name: offer.name,
            description: offer.description,
            where_to_buy: t("shop.buy_on_discord").into_owned(),
        }
    }
}

fn kind_label(kind: String) -> String {
    let key = match kind.as_str() {
        "ROLE" => "shop.kind_role",
        "ITEM" => "shop.kind_item",
        "SUBSCRIPTION" => "shop.kind_subscription",
        "CUSTOM" => "shop.kind_custom",
        _ => return kind,
    };
    t(key).into_owned()
}

/// `color` when it is written `#rrggbb`: it goes in the page's styles as is.
fn color_or_default(color: String) -> String {
    let is_color = color
        .strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
    if is_color {
        color
    } else {
        DEFAULT_ACCENT.to_string()
    }
}
