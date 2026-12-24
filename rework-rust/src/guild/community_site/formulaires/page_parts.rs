//! What is made from `/dashboard/{guild_id}/site`: the site, a page of it, and a
//! template of the gallery. The bot writes them and holds their limits.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{field_text, id_sent};

const PARENT: &str = "parentId";

/// The site made by the member, when it couldn't be composed from the server.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewSite {
    pub form: Forms,
}

/// A page of the site, empty until it is edited.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct NewSitePage {
    pub form: Forms,
}

/// The site of the server, given to the gallery.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SharedTemplate {
    pub form: Forms,
}

impl NewSite {
    pub const NAME: &'static str = "new_site";

    pub fn body(&self) -> Value {
        json!({
            "slug": field_text(&self.form, "slug"),
            "template": field_text(&self.form, "template"),
        })
    }
}

impl NewSitePage {
    pub const NAME: &'static str = "new_site_page";

    /// Only a page of the wiki goes under another.
    pub fn body(&self) -> Value {
        let kind = field_text(&self.form, "kind");
        let parent = if kind == "WIKI" {
            id_sent(&self.form, PARENT)
        } else {
            Value::Null
        };
        json!({ "kind": kind, "title": field_text(&self.form, "title"), PARENT: parent })
    }
}

impl SharedTemplate {
    pub const NAME: &'static str = "shared_template";

    pub fn body(&self) -> Value {
        json!({
            "name": field_text(&self.form, "name"),
            "description": field_text(&self.form, "description"),
            "category": field_text(&self.form, "category"),
        })
    }
}

impl FormAccess for NewSite {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["slug", "template"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for NewSitePage {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["kind", "title", PARENT] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for SharedTemplate {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["name", "description", "category"] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl RuniqueForm for NewSite {}
impl RuniqueForm for NewSitePage {}
impl RuniqueForm for SharedTemplate {}
