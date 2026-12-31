//! `POST /dashboard/{guild_id}/news/articles/new` and `…/articles/{article_id}/save`:
//! an article, new or not. `guild::news::articles` writes it and posts it on Discord.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use form_shared::settings_parts::{ON, field_text, toggle};

const TEXTS: [&str; 7] = [
    "title",
    "content",
    "summary",
    "imageUrl",
    "category",
    "subcategory",
    "publishMode",
];
const PUBLISHED: &str = "published";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ArticleContent {
    pub form: Forms,
}

impl ArticleContent {
    pub const NAME: &'static str = "article_content";

    /// What the route reads.
    pub fn body(&self) -> Value {
        let mut body = json!({ PUBLISHED: field_text(&self.form, PUBLISHED) == ON });
        for name in TEXTS {
            body[name] = json!(field_text(&self.form, name));
        }
        body
    }
}

impl FormAccess for ArticleContent {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        toggle(form, PUBLISHED);
    }
}

#[async_trait]
impl RuniqueForm for ArticleContent {
    async fn clean(&mut self) -> Result<(), StrMap> {
        let missing = ["title", "content"]
            .into_iter()
            .find(|name| field_text(&self.form, name).is_empty());
        missing.map_or(Ok(()), |name| {
            let why = t("dashboard.news_err_title_content_req").into_owned();
            Err(StrMap::from([(name.to_string(), why)]))
        })
    }
}
