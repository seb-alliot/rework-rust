//! `POST /dashboard/{guild_id}/news/configs/new`: the channel the articles of a
//! category are announced in (`guild::news::changes::link_category`).
use runique::{prelude::*, translation::t};

use crate::formulaires::shared::settings_parts::written;

const CATEGORY: &str = "category";
const SUBCATEGORY: &str = "subcategory";
const CHANNEL: &str = "channelId";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CategoryLink {
    pub form: Forms,
}

impl CategoryLink {
    pub const NAME: &'static str = "category_link";

    pub fn category(&self) -> &str {
        written(&self.form, CATEGORY)
    }

    pub fn subcategory(&self) -> &str {
        written(&self.form, SUBCATEGORY)
    }

    pub fn channel_id(&self) -> &str {
        written(&self.form, CHANNEL)
    }
}

impl FormAccess for CategoryLink {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in [CATEGORY, SUBCATEGORY, CHANNEL] {
            form.field(&TextField::plaintext(name));
        }
    }
}

#[async_trait]
impl RuniqueForm for CategoryLink {
    async fn clean(&mut self) -> Result<(), StrMap> {
        let missing = [CATEGORY, CHANNEL]
            .into_iter()
            .find(|name| written(&self.form, name).is_empty());
        missing.map_or(Ok(()), |name| {
            let why = t("dashboard.news_err_category_channel_req").into_owned();
            Err(StrMap::from([(name.to_string(), why)]))
        })
    }
}
