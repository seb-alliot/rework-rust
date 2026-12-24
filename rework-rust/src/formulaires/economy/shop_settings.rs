//! `PUT /api/shop-admin/{guild_id}/settings`: the server's shop, on Discord and
//! on the web (`guild::economy::shop::settings::write`). Nothing is refused:
//! what can't be read is ignored.
use runique::prelude::*;

use crate::{
    common::sent_values::cut,
    entities::shop_settings,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

/// The days an unpaid subscription keeps its role at most.
const MOST_GRACE_DAYS: i32 = 14;
const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 400;
const LONGEST_BANNER_URL: usize = 300;
const LONGEST_CSS: usize = 4000;

static HEX_COLOUR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^#[0-9A-Fa-f]{6}$").expect("the pattern is valid"));
static WEB_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^(?i:https?)://").expect("the pattern is valid"));

#[form(
    schema = shop_settings,
    fields = [
        enabled, approval_channel_id, log_channel_id, grace_days, web_shop_enabled,
        web_shop_title, web_shop_description, web_shop_accent_color, web_shop_banner_url,
        web_shop_custom_css
    ]
)]
pub struct ShopSettings;

impl ShopSettings {
    pub const NAME: &'static str = "settings";
}

#[async_trait]
impl RuniqueForm for ShopSettings {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        // Left empty, it stays as it is.
        form.field_required("grace_days", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value().to_string();
        let kept = match name {
            "web_shop_title" => cut(&sent, LONGEST_TITLE),
            "web_shop_description" => cut(&sent, LONGEST_DESCRIPTION),
            "web_shop_custom_css" => cut(&sent, LONGEST_CSS),
            "web_shop_accent_color" if !HEX_COLOUR.is_match(&sent) => "",
            "web_shop_banner_url" if !WEB_ADDRESS.is_match(&sent) => "",
            "web_shop_banner_url" => cut(&sent, LONGEST_BANNER_URL),
            "grace_days" => {
                if let Some(days) = self.cleaned::<i32>(name) {
                    self.add_value(name, &days.clamp(0, MOST_GRACE_DAYS).to_string());
                }
                return true;
            }
            _ => return true,
        };
        self.add_value(name, kept);
        true
    }
}
