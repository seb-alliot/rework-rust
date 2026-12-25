//! Whether the shop is open, where its orders go and its page on the web:
//! `/economy/boutique/settings`, and `PUT /api/shop-admin/{guild_id}/settings`
//! (`guild::economy::shop::settings::save_settings`). Nothing is refused: what can't be read is
//! ignored.
use runique::prelude::{serde_json::Value, *};

use base::common::web::sent_values::{cut_text, number};
use entities_games::shop_settings::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, ToggleIfShown, Words, WordsOrNull},
    describe,
};

/// The days an unpaid subscription keeps its role at most.
const MOST_GRACE_DAYS: f64 = 14.0;
const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 400;
const LONGEST_BANNER_URL: usize = 300;
const LONGEST_CSS: usize = 4000;

/// A text sent, trimmed and cut; `None` when empty or not a text.
fn non_empty_text(sent: &Value, longest: usize) -> Option<String> {
    let text = cut_text(sent.as_str()?.trim(), longest);
    (!text.is_empty()).then(|| text.to_string())
}

/// A Discord identifier: 17 to 20 digits.
fn is_snowflake(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn is_hex_colour(colour: &str) -> bool {
    colour
        .strip_prefix('#')
        .is_some_and(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_web_address(address: &str) -> bool {
    let lowered = address.to_ascii_lowercase();
    lowered.starts_with("http://") || lowered.starts_with("https://")
}

#[form(
    schema = shop_settings,
    fields = [
        enabled, approval_channel_id, log_channel_id, grace_days, web_shop_enabled, web_shop_title,
        web_shop_description, web_shop_accent_color, web_shop_banner_url, web_shop_custom_css
    ]
)]
pub struct ShopSettings;

/// `shownColor`: the colour the page showed, which isn't saved when it stays.
impl PageForm for ShopSettings {
    const NAME: &'static str = "shop_rules";
    const FIELDS: &'static [Field] = &[
        ("enabled", ToggleIfShown),
        ("approvalChannelId", WordsOrNull),
        ("logChannelId", WordsOrNull),
        ("graceDays", Number),
        ("webShopEnabled", ToggleIfShown),
        ("webShopTitle", Words),
        ("webShopAccentColor", Words),
        ("shownColor", Words),
        ("webShopDescription", Words),
        ("webShopBannerUrl", Words),
        ("webShopCustomCss", Words),
    ];
}

impl RuniqueForm for ShopSettings {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl ShopSettings {
    /// What `sent` changes: what is left out stays as it is.
    pub fn read(sent: &Value) -> ActiveModel {
        let mut changes = <ActiveModel as Default>::default();
        if let Some(enabled) = sent.get("enabled").and_then(Value::as_bool) {
            changes.enabled = Set(enabled);
        }
        // A channel that isn't an identifier changes nothing; none clears it.
        let channel = |name: &str| match sent.get(name)? {
            Value::Null => Some(None),
            Value::String(id) if id.is_empty() => Some(None),
            Value::String(id) if is_snowflake(id) => Some(Some(id.clone())),
            _ => None,
        };
        if let Some(channel) = channel("approvalChannelId") {
            changes.approval_channel_id = Set(channel);
        }
        if let Some(channel) = channel("logChannelId") {
            changes.log_channel_id = Set(channel);
        }
        if let Some(days) = number(sent.get("graceDays")) {
            changes.grace_days = Set(days.floor().clamp(0.0, MOST_GRACE_DAYS) as i32);
        }
        if let Some(enabled) = sent.get("webShopEnabled").and_then(Value::as_bool) {
            changes.web_shop_enabled = Set(enabled);
        }
        if let Some(value) = sent.get("webShopTitle") {
            changes.web_shop_title = Set(non_empty_text(value, LONGEST_TITLE));
        }
        if let Some(value) = sent.get("webShopDescription") {
            changes.web_shop_description = Set(non_empty_text(value, LONGEST_DESCRIPTION));
        }
        if let Some(value) = sent.get("webShopAccentColor") {
            let colour = value
                .as_str()
                .map(str::trim)
                .filter(|colour| is_hex_colour(colour));
            changes.web_shop_accent_color = Set(colour.map(String::from));
        }
        if let Some(value) = sent.get("webShopBannerUrl") {
            let address = value
                .as_str()
                .map(|address| cut_text(address.trim(), LONGEST_BANNER_URL))
                .filter(|address| is_web_address(address));
            changes.web_shop_banner_url = Set(address.map(String::from));
        }
        if let Some(value) = sent.get("webShopCustomCss") {
            // Kept as written: spaces matter in a style sheet.
            let css = value
                .as_str()
                .map(|css| cut_text(css, LONGEST_CSS))
                .filter(|css| !css.is_empty());
            changes.web_shop_custom_css = Set(css.map(String::from));
        }
        changes
    }
}
