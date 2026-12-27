//! What the form of the cards sends. The cards say it: a part hidden by the value
//! of another field is turned off in the page, and isn't changed.
use runique::{http::request::Request as Page, prelude::*};

use super::{Card, Config, Field, Row, When};
use base_web::response::Failure;
use forms_settings_cards::{CardSettings, Kind, Setting, Written};
use tools::forms::htmx_forms::{check_token, why_refused};

/// The settings of `cards`, and those of `others`, that the page draws by itself,
/// as they were sent. Whoever calls it has checked the rights of the member.
pub async fn read_sent<'a>(
    request: &Page,
    cards: impl IntoIterator<Item = &'a Card>,
    others: Vec<Setting>,
) -> Result<Config, Failure> {
    check_token(request)?;
    let nothing = StrMap::new();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let mut settings = others;
    for card in cards {
        add_card(&mut settings, card, sent);
    }
    let mut form = request.form::<CardSettings>(CardSettings::NAME);
    form.hold(&settings, sent);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.body(&settings)),
        Err(form) => Err(why_refused(form.forms())),
    }
}

fn add_card(settings: &mut Vec<Setting>, card: &Card, sent: &StrMap) {
    if card.locked {
        return;
    }
    for row in &card.rows {
        add_row(settings, row, sent);
    }
    if let Some(switch) = &card.switch {
        add(settings, switch.name, Kind::Switch);
        if sent.contains_key(switch.name) {
            for row in &card.when_on {
                add_row(settings, row, sent);
            }
        }
    }
}

fn add_row(settings: &mut Vec<Setting>, row: &Row, sent: &StrMap) {
    match row {
        Row::Switch { name, .. } => add(settings, name, Kind::Switch),
        Row::Boxes {
            unlisted,
            boxes,
            when,
            ..
        } if is_shown(when.as_ref(), sent) => {
            if unlisted.is_empty() {
                for tick in boxes {
                    add(settings, &tick.name, Kind::Switch);
                }
            } else {
                let values = boxes.iter().map(|tick| tick.name.clone()).collect();
                add(settings, unlisted, Kind::Unticked(values));
            }
        }
        Row::Fields {
            with_any,
            when,
            fields,
            ..
        } => {
            let is_with =
                with_any.is_empty() || with_any.split(' ').any(|switch| sent.contains_key(switch));
            if is_with && is_shown(when.as_ref(), sent) {
                for field in fields {
                    add_field(settings, field, sent);
                }
            }
        }
        Row::Chips { name, chips, .. } => {
            let ids = chips.iter().map(|chip| chip.id.clone()).collect();
            add(settings, name, Kind::List(Some(ids)));
        }
        Row::Boxes { .. } | Row::Link { .. } | Row::Note { .. } | Row::Callout { .. } => {}
    }
}

fn add_field(settings: &mut Vec<Setting>, field: &Field, sent: &StrMap) {
    if let Field::Number { when, .. } | Field::Choice { when, .. } = field
        && !is_shown(when.as_ref(), sent)
    {
        return;
    }
    let (name, kind) = match field {
        Field::Number { name, min, max, .. } | Field::Range { name, min, max, .. } => (
            name,
            Kind::Whole {
                min: *min,
                max: *max,
            },
        ),
        Field::Decimal { name, min, max, .. } => (
            name,
            Kind::Decimal {
                min: *min,
                max: *max,
            },
        ),
        Field::Choice {
            name,
            options,
            sent: written,
            ..
        } => {
            let written = match *written {
                "or_null" => Written::OrNull,
                "number" => Written::Number,
                _ => Written::Text,
            };
            let values = options.iter().map(|option| option.value.clone()).collect();
            (name, Kind::Choice(values, written))
        }
        Field::Text { name, .. } => (name, Kind::Text),
        Field::Lines {
            name, lowercase, ..
        } => (
            name,
            Kind::Lines {
                is_lowercase: *lowercase,
            },
        ),
        Field::Many {
            name,
            options,
            values,
            ..
        } => {
            // A saved value that is gone from Discord is still in the list.
            let options = options.iter().map(|option| &option.id);
            let offered = options.chain(values).cloned().collect();
            (name, Kind::List(Some(offered)))
        }
        Field::Ids { name, .. } => (name, Kind::List(None)),
    };
    add(settings, name, kind);
}

fn add(settings: &mut Vec<Setting>, name: &str, kind: Kind) {
    settings.push(Setting {
        name: name.to_string(),
        kind,
    });
}

/// Whether the part `when` hides was shown, by what the form says.
fn is_shown(when: Option<&When>, sent: &StrMap) -> bool {
    when.is_none_or(|when| {
        let value = sent.get(when.field).map_or("", String::as_str);
        when.holds(value)
    })
}
