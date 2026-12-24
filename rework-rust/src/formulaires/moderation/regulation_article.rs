//! `POST /api/dashboard/guilds/{guild_id}/regulation/articles` and
//! `PATCH /api/dashboard/guilds/{guild_id}/regulation/articles/{article_id}`:
//! an article of the rules
//! (`guild::moderation::regulation::article_changes::add`,
//! `guild::moderation::regulation::article_changes::change`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::guild_regulation_article,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(
    schema = guild_regulation_article,
    fields = [title, description, emoji, enabled, sort_order]
)]
pub struct RegulationArticle;

impl RegulationArticle {
    /// `{article_id}` of the address names the row to change.
    pub const NAME: &'static str = "article";
}

impl RuniqueForm for RegulationArticle {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["title", "description"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t("api.regulation_article_incomplete")));
            }
        }
        // Without a rank, a new article goes last and another one stays.
        form.field_required("sort_order", false);
    }
}
