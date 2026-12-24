//! `POST /dashboard/{guild_id}/regulation/articles/new` and
//! `…/regulation/articles/{article_id}`: an article of the rules, new or not
//! (`guild::moderation::regulation::article_changes`).
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{
    entities::guild_regulation_article,
    formulaires::shared::{
        leave_labels_to_page,
        settings_parts::{ON, toggle, written},
    },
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
            TITLE: written(&self.form, TITLE),
            DESCRIPTION: written(&self.form, DESCRIPTION),
            EMOJI: written(&self.form, EMOJI),
            ENABLED: written(&self.form, ENABLED) == ON,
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
