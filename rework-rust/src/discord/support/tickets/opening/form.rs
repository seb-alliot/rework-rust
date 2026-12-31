//! The form that opens a ticket.
use super::{
    create,
    fields::{Question, Style, TypeForm},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::forms::{Form, TextField},
    sending::calls::Call,
};
use guild_tickets::{
    cycle::{limits::panel_types::PanelType, opening::Wanted},
    setup::settings::TicketSettings,
};

pub const LONGEST_TITLE: usize = 45;
const LONGEST_LABEL: usize = 45;
const LONGEST_HINT: usize = 100;

/// The fields of a form without questions of its own.
pub const REASON: &str = "reason";
pub const DESCRIPTION: &str = "description";

/// Shows the form of the type; opens the ticket at once when there is nothing to ask in it.
// Bot: `showTicketOpeningModal`.
pub async fn show(
    call: &Call,
    guild_id: &str,
    settings: &TicketSettings,
    kind: &PanelType,
) -> Result<(), Failed> {
    let lang = call.lang;
    let asked = TypeForm::of(settings, kind);
    let unasked = if !asked.is_on {
        Some("y3_ticket_no_desc_form_disabled")
    } else if asked.is_all_in_ticket {
        Some("y3_ticket_questions_in_ticket")
    } else {
        None
    };
    if let Some(description) = unasked {
        call.answer_later_privately().await?;
        let description = said(lang, description);
        let wanted = Wanted {
            type_id: Some(&kind.id),
            subject: &kind.label,
            description: &description,
        };
        return create(call, guild_id, settings, wanted).await;
    }

    let title = cut_text(&kind.label, LONGEST_TITLE);
    let form = Form::new(format!("modal:ticket:open:{}", kind.id), title);
    let form = if asked.in_form.is_empty() {
        let told = |name: &str| said(lang, &format!("y3_ticket_modal_{name}"));
        let mut reason = reason_field(told("reason_ph"));
        let mut description = description_field(told("desc_ph"));
        if kind.label.to_lowercase().contains("salon") {
            reason = reason.holding(told("channel_request"));
            description = description.holding(told("channel_desc"));
        }
        form.with(told("reason_label"), reason)
            .with(told("desc_label"), description)
    } else {
        asked.in_form.iter().fold(form, |form, question| {
            form.with(cut_text(&question.label, LONGEST_LABEL), drawn(question))
        })
    };
    call.open_form(&form).await
}

pub fn reason_field(hint: String) -> TextField {
    TextField::line(REASON).hint(hint).at_most(100)
}

pub fn description_field(hint: String) -> TextField {
    TextField::paragraph(DESCRIPTION).hint(hint).at_most(1000)
}

fn drawn(question: &Question) -> TextField {
    let mut field = match question.style {
        Style::Paragraph => TextField::paragraph(&question.id),
        _ => TextField::line(&question.id),
    };
    if !question.is_required {
        field = field.optional();
    }
    if let Some(hint) = &question.hint {
        field = field.hint(cut_text(hint, LONGEST_HINT));
    }
    if let Some(longest) = question.longest {
        field = field.at_most(longest);
    }
    if let Some(shortest) = question.shortest {
        field = field.at_least(shortest);
    }
    field
}
