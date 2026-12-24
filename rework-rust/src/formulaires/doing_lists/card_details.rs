//! `PATCH /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}`:
//! what changes on a card (`guild::doing_lists::cards::change`). The route reads
//! its place (`columnId`, `index`) and who it is given to (`assigneeId`).
//! `labels` and `checklist` go as JSON.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::sent_values::cut,
    entities::doing_list_item,
    formulaires::shared::{
        leave_labels_to_page, once_each, refuse, sent_as, sent_in_camel_case, texts_in,
    },
};

const PRIORITIES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];
const KINDS: [&str; 4] = ["TASK", "BUG", "STORY", "EPIC"];
const LONGEST_TITLE: usize = 200;
const LONGEST_DESCRIPTION: usize = 4000;
const LONGEST_LABEL: usize = 30;
const MOST_LABELS: usize = 10;

/// In the order of the route.
#[form(
    schema = doing_list_item,
    fields = [
        title, description, priority, due_date, labels, checklist, kind, estimate, parent_id
    ]
)]
pub struct CardDetails;

impl CardDetails {
    /// `save` changes the card of the address, `{item_id}`.
    pub const NAME: &'static str = "item";
}

#[async_trait]
impl RuniqueForm for CardDetails {
    fn customize(form: &mut Forms) {
        if let Some(title) = form.field_mut("title") {
            title.set_required(true, Some(&t("api.list_card_title_missing")));
        }
        let why = t("api.list_estimate_invalid");
        form.field(
            &NumericField::integer("estimate")
                .min(0.0, &why)
                .max(999.0, &why),
        );
        form.field_required("checklist", false)
            .field_required("kind", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        sent_as(form, "kind", "type");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            _ if sent.is_empty() => return true,
            "title" => cut(sent, LONGEST_TITLE).to_string(),
            "description" => cut(sent, LONGEST_DESCRIPTION).to_string(),
            "priority" if !PRIORITIES.contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.list_priority_unknown");
            }
            "kind" if !KINDS.contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.list_card_kind_unknown");
            }
            "labels" => {
                let labels = texts_in(sent).into_iter();
                let labels = labels.map(|label| cut(label.trim(), LONGEST_LABEL).to_string());
                let mut labels = once_each(labels.filter(|label| !label.is_empty()));
                labels.truncate(MOST_LABELS);
                json!(labels).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
