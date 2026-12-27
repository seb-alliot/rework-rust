//! A form in each of its states.
use form_shared::refuse_saying;
use runique::{
    http::request::Request as Page,
    prelude::{RuniqueForm, Serialize, StatusCode},
};

#[derive(Serialize)]
pub struct Shown<F> {
    state: String,
    form: F,
}

/// Four forms, each with its own name, filled by `fill` as their page and their
/// route do.
pub fn four<F: RuniqueForm>(
    page: &Page,
    names: [&'static str; 4],
    fill: impl Fn(&mut F),
) -> [F; 4] {
    names.map(|name| {
        let mut form = page.form::<F>(name);
        fill(&mut form);
        form
    })
}

/// What only the database refuses: the status of the route, the field it is shown
/// under, and its text.
pub type Stored = (StatusCode, &'static str, String);

/// `sent`: what is refused, by the name the form gives the field. Empty for a
/// form that refuses nothing.
pub async fn in_every_state<F: RuniqueForm>(
    [opened, mut refused, mut full, mut locked]: [F; 4],
    sent: &[(&str, &str)],
    stored: Option<Stored>,
) -> Vec<Shown<F>> {
    let mut shown = vec![Shown {
        state: "Normal".to_string(),
        form: opened,
    }];
    if !sent.is_empty() {
        for (name, value) in sent {
            // The first value marks the form as sent: an empty one doesn't.
            refused.add_value(name, "x").add_value(name, value);
        }
        refused.is_valid().await;
        shown.push(Shown {
            state: "En erreur".to_string(),
            form: refused,
        });
    }
    if let Some((status, field, why)) = stored {
        let state = format!("Refusé par la base ({})", status.as_u16());
        refuse_saying(full.forms_mut(), field, why);
        shown.push(Shown { state, form: full });
    }
    for (_, field) in locked.forms_mut().fields_mut() {
        field.set_disabled(true, None);
    }
    shown.push(Shown {
        state: "Verrouillé".to_string(),
        form: locked,
    });
    shown
}

/// Gives the template the states of a form under `$name`.
macro_rules! show {
    ($page:ident, $name:literal, $sent:expr, $fill:expr) => {
        show!($page, $name, $sent, $fill, None);
    };
    ($page:ident, $name:literal, $sent:expr, $fill:expr, $stored:expr) => {
        let names = [
            $name,
            concat!($name, "_refused"),
            concat!($name, "_full"),
            concat!($name, "_locked"),
        ];
        let forms = four(&$page, names, $fill);
        let shown = in_every_state(forms, &$sent, $stored).await;
        $page.context.insert($name, &shown);
    };
}

pub fn named(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(value, label)| ((*value).to_string(), (*label).to_string()))
        .collect()
}

pub(crate) use show;
