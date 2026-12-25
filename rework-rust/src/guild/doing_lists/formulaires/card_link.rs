//! `POST /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links`:
//! ties a card to another (`guild::doing_lists::card_thread::add_link`). The kind
//! comes as `BLOCKS:in` when the card is the target ("is blocked by", "is duplicated
//! by").
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_team::doing_list_item_link;
use form_shared::{leave_labels_to_page, name_field_as, refuse, settings_parts::field_text};

const KINDS: [&str; 3] = ["BLOCKS", "RELATES", "DUPLICATES"];
const UNKNOWN: &str = "api.list_link_kind_unknown";

#[form(schema = doing_list_item_link, fields = [kind, to_id])]
pub struct CardLink;

impl CardLink {
    pub const NAME: &'static str = "card_link";

    /// What the route reads.
    pub fn body(&self) -> Value {
        let (kind, inward) = kind_in(field_text(&self.form, "kind"));
        json!({
            "type": kind,
            "targetId": field_text(&self.form, "to_id"),
            "inward": inward,
        })
    }
}

#[async_trait]
impl RuniqueForm for CardLink {
    fn customize(form: &mut Forms) {
        for (name, why) in [
            ("kind", UNKNOWN),
            ("to_id", "api.list_link_target_not_found"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        leave_labels_to_page(form);
        name_field_as(form, "kind", "type");
        name_field_as(form, "to_id", "targetId");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        name != "kind"
            || KINDS.contains(&kind_in(self.form.fields()[name].value()).0)
            || refuse(self.forms_mut(), name, UNKNOWN)
    }
}

/// The kind, and whether the card is the target.
fn kind_in(sent: &str) -> (&str, bool) {
    let (kind, way) = sent.split_once(':').unwrap_or((sent, ""));
    (kind, way == "in")
}
