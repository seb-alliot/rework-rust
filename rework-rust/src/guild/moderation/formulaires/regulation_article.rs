//! `POST /dashboard/{guild_id}/regulation/articles/new` and
//! `…/regulation/articles/{article_id}`: an article of the rules, new or not
//! (`guild::moderation::regulation::article_changes`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_servers::guild_regulation_article;
use form_shared::{
    leave_labels_to_page,
    settings_parts::{ON, field_text, toggle},
};

const TITLE: &str = "title";
const DESCRIPTION: &str = "description";
const EMOJI: &str = "emoji";
const ENABLED: &str = "enabled";

#[form(
    schema = guild_regulation_article,
    fields = [title, description, emoji, enabled]
)]
pub struct RegulationArticle;

impl RegulationArticle {
    pub const NAME: &'static str = "article";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            TITLE: field_text(&self.form, TITLE),
            DESCRIPTION: field_text(&self.form, DESCRIPTION),
            EMOJI: field_text(&self.form, EMOJI),
            ENABLED: field_text(&self.form, ENABLED) == ON,
        })
    }
}

impl RuniqueForm for RegulationArticle {
    fn customize(form: &mut Forms) {
        // Discord writes an emoji of a server between `<` and `>`: a tag for the
        // other fields.
        for name in [TITLE, DESCRIPTION, EMOJI] {
            form.field(&TextField::plaintext(name));
        }
        toggle(form, ENABLED);
        leave_labels_to_page(form);
        for name in [TITLE, DESCRIPTION] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t("api.regulation_article_incomplete")));
            }
        }
    }
}
