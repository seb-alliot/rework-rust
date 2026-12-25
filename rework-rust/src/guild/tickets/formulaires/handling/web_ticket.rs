//! `POST /api/public/tickets/{guild_id}`: a ticket opened from the web form
//! (`guild::tickets::outside_discord::open`, which makes the link of the ticket,
//! gives who asks and looks for the type among those of the server).
use runique::{prelude::*, translation::t};

use base::common::web::sent_values::cut_text;
use entities_support::ticket;
use form_shared::{leave_labels_to_page, name_field_as, refuse};

pub const LONGEST_MESSAGE: usize = 4000;
const LONGEST_NAME: usize = 80;
const LONGEST_EMAIL: usize = 160;
const LONGEST_SUBJECT: usize = 200;
/// Before the account a visitor types, which nobody checks.
const DECLARED_ACCOUNT: &str = "ID Discord déclaré (non vérifié) : ";

#[form(schema = ticket, fields = [username, reason, description, requester_email, ticket_type_id])]
pub struct WebTicket;

impl WebTicket {
    pub const NAME: &'static str = "web_ticket";
}

/// `name@domain.end`, without a space nor another `@`.
fn looks_like_email(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else {
        return false;
    };
    let has_end = domain
        .char_indices()
        .any(|(at, letter)| letter == '.' && at > 0 && at + 1 < domain.len());
    !name.is_empty() && !domain.contains('@') && has_end && !text.contains(char::is_whitespace)
}

#[async_trait]
impl RuniqueForm for WebTicket {
    fn customize(form: &mut Forms) {
        // No column has it: `clean` adds it to the text.
        form.field(&TextField::text("discord_id"));
        leave_labels_to_page(form);
        for (name, sent) in [
            ("username", "name"),
            ("reason", "subject"),
            ("requester_email", "email"),
            ("ticket_type_id", "ticketTypeId"),
            ("discord_id", "discordId"),
        ] {
            name_field_as(form, name, sent);
        }
        for name in ["username", "reason", "description"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t("api.ticket_fields_required").as_ref()));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let longest = match name {
            "username" => LONGEST_NAME,
            "reason" => LONGEST_SUBJECT,
            "description" => LONGEST_MESSAGE,
            "requester_email" => LONGEST_EMAIL,
            _ => return true,
        };
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        let kept = cut_text(&sent, longest);
        if name == "requester_email" && !kept.is_empty() && !looks_like_email(kept) {
            return refuse(&mut self.form, name, "api.ticket_email_invalid");
        }
        self.add_value(name, kept);
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let account = self.cleaned::<String>("discord_id").filter(|account| {
            (17..=20).contains(&account.len()) && account.bytes().all(|byte| byte.is_ascii_digit())
        });
        if let Some(account) = account {
            let description = self.cleaned::<String>("description").unwrap_or_default();
            let told = format!("{description}\n\n{DECLARED_ACCOUNT}{account}");
            self.add_value("description", &told);
        }
        Ok(())
    }
}
