//! `POST /api/dashboard/guilds/{guild_id}/doing-lists/{list_id}/items`: a card
//! with a title (`guild::doing_lists::cards`). Sent from three places.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use base::common::web::sent_values::cut_text;
use entities_team::doing_list_item;
use form_shared::{
    leave_labels_to_page, name_field_as, sent_in_camel_case,
    settings_parts::{field_text, id_sent},
};

const KINDS: [&str; 4] = ["TASK", "BUG", "STORY", "EPIC"];
const LONGEST_TITLE: usize = 200;

#[form(schema = doing_list_item, fields = [title, column_id, parent_id, kind])]
pub struct NewCard;

impl NewCard {
    pub const NAME: &'static str = "card";

    /// What the route reads.
    pub fn body(&self) -> Value {
        json!({
            "title": field_text(&self.form, "title"),
            "columnId": id_sent(&self.form, "column_id"),
            "parentId": id_sent(&self.form, "parent_id"),
            "type": id_sent(&self.form, "kind"),
        })
    }

    /// At the bottom of a step of the board.
    pub fn on_board(&mut self) {
        self.ask("dashboard.dl_add_item_ph");
        self.stop_when_blank();
    }

    /// On the file of the card `parent_id`.
    pub fn under(&mut self, parent_id: &str) {
        self.ask("dashboard.dl_card_subtask_ph");
        self.stop_when_blank();
        if let Some(parent) = self.form.field_mut("parent_id") {
            parent.set_value(parent_id);
        }
    }

    /// A mission given to an apprentice, from their trial period.
    pub fn as_mission(&mut self) {
        self.ask("dashboard.tu_mission_ph");
    }

    fn ask(&mut self, what: &str) {
        let what = t(what);
        self.form
            .field_placeholder("title", &what)
            .field_attr("title", "aria-label", &what);
    }

    /// `doing_lists/board.js` doesn't send a blank `data-filled`: the browser
    /// has nothing to ask.
    fn stop_when_blank(&mut self) {
        self.form
            .field_required("title", false)
            .field_attr("title", "autocomplete", "off")
            .field_attr("title", "data-filled", "");
    }
}

#[async_trait]
impl RuniqueForm for NewCard {
    fn customize(form: &mut Forms) {
        form.field(&TextField::plaintext("title"));
        if let Some(title) = form.field_mut("title") {
            title.set_required(true, Some(&t("api.list_card_title_missing")));
        }
        form.field_attr("title", "maxlength", &LONGEST_TITLE.to_string());
        for name in ["column_id", "parent_id", "kind"] {
            form.field(&HiddenField::new(name));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        name_field_as(form, "kind", "type");
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            "title" => cut_text(sent, LONGEST_TITLE).to_string(),
            // A kind that isn't one is a task.
            "kind" if !KINDS.contains(&sent) => KINDS[0].to_string(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
