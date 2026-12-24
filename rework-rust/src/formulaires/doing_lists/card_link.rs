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

use crate::{
    entities::doing_list_item_link,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as, settings_parts::written},
};

const KINDS: [&str; 3] = ["BLOCKS", "RELATES", "DUPLICATES"];
const UNKNOWN: &str = "api.list_link_kind_unknown";

#[form(schema = doing_list_item_link, fields = [kind, to_id])]
pub struct CardLink;

impl CardLink {
    pub const NAME: &'static str = "card_link";

    /// What the route reads.
    pub fn body(&self) -> Value {
        let (kind, inward) = kind_in(written(&self.form, "kind"));
        json!({
            "type": kind,
            "targetId": written(&self.form, "to_id"),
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
        sent_as(form, "kind", "type");
        sent_as(form, "to_id", "targetId");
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
