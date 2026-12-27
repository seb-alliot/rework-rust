//! What opens over the page: a form, a secret or a delivery.
use runique::prelude::Serialize;

use super::{deliveries::Sent, form::Form, page_texts::WINDOW_TEXTS};
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

/// The secret of a webhook, for the one who asked to see it.
#[derive(Serialize)]
pub(super) struct Shown {
    pub(super) secret: String,
    pub(super) is_new: bool,
}

/// What `pages/dashboard/integrations/_webhook_window.html` shows: one of the three.
#[derive(Serialize)]
pub(super) struct Window {
    form: Option<Form>,
    secret: Option<Shown>,
    delivery: Option<Sent>,
    text: &'static Texts,
}

impl Window {
    fn empty() -> Self {
        Self {
            form: None,
            secret: None,
            delivery: None,
            text: kept_texts(WINDOW_TEXTS),
        }
    }

    pub(super) fn of_form(form: Form) -> Self {
        Self {
            form: Some(form),
            ..Self::empty()
        }
    }

    pub(super) fn of_secret(secret: Shown) -> Self {
        Self {
            secret: Some(secret),
            ..Self::empty()
        }
    }

    pub(super) fn of_delivery(delivery: Sent) -> Self {
        Self {
            delivery: Some(delivery),
            ..Self::empty()
        }
    }
}
