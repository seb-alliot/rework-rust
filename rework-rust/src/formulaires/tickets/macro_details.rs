//! `POST /api/dashboard/guilds/{guild_id}/tickets/macros` and
//! `PATCH /api/dashboard/guilds/{guild_id}/tickets/macros/{macro_id}`: an
//! answer the staff sends in one click (`guild::tickets::macros::add`,
//! `guild::tickets::macros::change`). The lists go as JSON; the route gives
//! `guild_id`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::sent_values::cut,
    entities::ticket_macro,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_KEYWORD: usize = 60;
const MOST_IN_A_LIST: usize = 50;

/// What is longer is cut.
const LONGEST: [(&str, usize); 7] = [
    ("name", 100),
    // What a Discord message holds: longer, sending would fail when the staff
    // clicks, not when the macro is saved.
    ("content", 2000),
    ("category", 60),
    // A custom emoji, `<a:name:id>`, is longer than it looks.
    ("emoji", 64),
    ("set_ticket_type_id", 100),
    ("add_role_id", 40),
    ("remove_role_id", 40),
];

#[form(
    schema = ticket_macro,
    fields = [
        name, category, emoji, content, enabled, position, ticket_type_ids, allowed_role_ids,
        keywords, auto_send_on_open, set_ticket_type_id, add_role_id, remove_role_id,
        request_satisfaction, close_ticket
    ]
)]
pub struct MacroDetails;

impl MacroDetails {
    pub const NAME: &'static str = "macro";
}

#[async_trait]
impl RuniqueForm for MacroDetails {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for (name, why) in [
            ("name", "api.ticket_macro_needs_name"),
            ("content", "api.ticket_macro_needs_content"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(why).as_ref()));
            }
        }
        form.field_required("position", false);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, longest)) = LONGEST.iter().find(|(text, _)| *text == name) {
            let text = self.cleaned::<String>(name).unwrap_or_default();
            self.add_value(name, cut(&text, *longest));
            return true;
        }
        match name {
            "position" => {
                let place = self.cleaned::<i32>(name).unwrap_or_default();
                self.add_value(name, &place.max(0).to_string());
            }
            "ticket_type_ids" | "allowed_role_ids" | "keywords" => {
                let sent = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                let kept: Vec<&str> = sent
                    .iter()
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| match name {
                        "keywords" => cut(text.trim(), LONGEST_KEYWORD),
                        _ => text.as_str(),
                    })
                    .take(MOST_IN_A_LIST)
                    .collect();
                self.add_value(name, &json!(kept).to_string());
            }
            _ => {}
        }
        true
    }
}
