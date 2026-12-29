//! What the address of the page asks for, and the addresses that ask for it.
use runique::http::request::Request as Page;

use super::deliveries::OUTCOMES;

/// What the address asks for.
#[derive(Default)]
pub(super) struct Asked {
    pub(super) id: Option<String>,
    pub(super) new: bool,
    pub(super) edit: bool,
    /// One of `OUTCOMES`.
    pub(super) status: Option<String>,
    pub(super) cursor: Option<String>,
    pub(super) delivery: Option<String>,
}

impl Asked {
    pub(super) fn by(request: &Page) -> Self {
        let named = |name: &str| request.get_query(name).map(str::to_string);
        let is_known = |status: &String| OUTCOMES.iter().any(|(name, ..)| name == status);
        Self {
            // The buttons of a webhook name it in their own address.
            id: request
                .get_path("webhook_id")
                .map(str::to_string)
                .or_else(|| named("id")),
            new: named("new").is_some(),
            edit: named("edit").is_some(),
            status: named("status").filter(is_known),
            cursor: named("cursor"),
            delivery: named("delivery"),
        }
    }

    /// The address of the webhook, its log filtered as it is.
    pub(super) fn address(&self, page: &str) -> String {
        let Some(id) = &self.id else {
            return page.to_string();
        };
        let here = format!("{page}/{}", runique::urlencoding::encode(id));
        filtered(&here, self.status.as_deref())
    }

    pub(super) fn is_window(&self) -> bool {
        self.new || self.edit || self.delivery.is_some()
    }
}

/// The address of a webhook, its log showing the deliveries of `status`.
pub(super) fn filtered(hook: &str, status: Option<&str>) -> String {
    match status {
        Some(status) => address_with(hook, "status", status),
        None => hook.to_string(),
    }
}

/// `address`, which also asks for `name`.
pub(super) fn address_with(address: &str, name: &str, value: &str) -> String {
    let sign = if address.contains('?') { '&' } else { '?' };
    format!("{address}{sign}{name}={value}")
}
