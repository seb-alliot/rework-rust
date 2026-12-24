//! `POST /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}/links`:
//! ties a card to another (`guild::doing_lists::card_thread::add_link`). With
//! `inward`, which the route reads, the card is the target ("is blocked by", "is
//! duplicated by").
use runique::{prelude::*, translation::t};

use crate::{
    entities::doing_list_item_link,
    formulaires::shared::{leave_labels_to_page, refuse, sent_as},
};

const KINDS: [&str; 3] = ["BLOCKS", "RELATES", "DUPLICATES"];
const UNKNOWN: &str = "api.list_link_kind_unknown";

#[form(schema = doing_list_item_link, fields = [kind, to_id])]
pub struct CardLink;

impl CardLink {
    pub const NAME: &'static str = "card_link";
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
            || KINDS.contains(&self.form.fields()[name].value())
            || refuse(self.forms_mut(), name, UNKNOWN)
    }
}
