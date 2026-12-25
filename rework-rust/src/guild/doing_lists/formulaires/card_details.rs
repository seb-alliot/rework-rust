//! `PATCH /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items/{item_id}`:
//! what changes on a card (`guild::doing_lists::cards::change`). `labels` and
//! `checklist` go as JSON, and `changed` names the fields that did: the thread of the
//! card tells those the route is given.
use chrono::{NaiveDate, NaiveTime};
use runique::{
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::doing_list_item;
use form_shared::{
    leave_labels_to_page, name_field_as, once_each, refuse, sent_in_camel_case,
    settings_parts::{field_text, id_sent, ids_sent, several_ids},
    texts_in,
};

const PRIORITIES: [&str; 3] = ["LOW", "MEDIUM", "HIGH"];
const KINDS: [&str; 4] = ["TASK", "BUG", "STORY", "EPIC"];
const LONGEST_TITLE: usize = 200;
const LONGEST_DESCRIPTION: usize = 4000;
const LONGEST_LABEL: usize = 30;
const MOST_LABELS: usize = 10;
const CHANGED: &str = "changed";

/// In the order of the route.
#[form(
    schema = doing_list_item,
    fields = [
        title, description, priority, due_date, labels, checklist, kind, estimate, parent_id
    ]
)]
pub struct CardDetails;

impl CardDetails {
    pub const NAME: &'static str = "item";

    /// What the route reads: what changed alone. `instant` gives the moment of a time
    /// written where the server is; a card is due at noon.
    pub fn body(&self, instant: impl Fn(NaiveDateTime) -> DateTime<Utc>) -> Value {
        let form = &self.form;
        let read_as_json = |name| serde_json::from_str::<Value>(field_text(form, name)).ok();
        let changes = ids_sent(form, CHANGED).into_iter().filter_map(|name| {
            let value = match name.as_str() {
                "title" => json!(field_text(form, "title")),
                "description" => id_sent(form, "description"),
                "priority" => id_sent(form, "priority"),
                "dueDate" => {
                    let sent = field_text(form, "due_date");
                    let noon = NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default();
                    match sent.parse::<NaiveDate>() {
                        Ok(day) => json!(instant(day.and_time(noon))),
                        Err(_) => id_sent(form, "due_date"),
                    }
                }
                "labels" => read_as_json("labels")?,
                "checklist" => read_as_json("checklist")?,
                "type" => json!(field_text(form, "kind")),
                "estimate" => json!(field_text(form, "estimate").parse::<i64>().ok()),
                "parentId" => id_sent(form, "parent_id"),
                "columnId" => json!(field_text(form, "columnId")),
                "assigneeId" => id_sent(form, "assigneeId"),
                _ => return None,
            };
            Some((name, value))
        });
        Value::Object(Map::from_iter(changes))
    }
}

#[async_trait]
impl RuniqueForm for CardDetails {
    fn customize(form: &mut Forms) {
        for name in ["title", "description", "due_date", "columnId", "assigneeId"] {
            form.field(&TextField::plaintext(name));
        }
        several_ids(form, CHANGED);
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
        name_field_as(form, "kind", "type");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            _ if sent.is_empty() => return true,
            "title" => cut_text(sent, LONGEST_TITLE).to_string(),
            "description" => cut_text(sent, LONGEST_DESCRIPTION).to_string(),
            "priority" if !PRIORITIES.contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.list_priority_unknown");
            }
            "kind" if !KINDS.contains(&sent) => {
                return refuse(self.forms_mut(), name, "api.list_card_kind_unknown");
            }
            "labels" => {
                let labels = texts_in(sent).into_iter();
                let labels = labels.map(|label| cut_text(label.trim(), LONGEST_LABEL).to_string());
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
