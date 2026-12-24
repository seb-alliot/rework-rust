//! The other servers and tools tied to this one.
pub mod linked_channels;
pub mod outgoing_webhooks;
pub mod server_network;
pub mod staff_servers;

use runique::{http::request::Request as Page, prelude::*};

use crate::{
    common::response::Failure,
    pages::dashboard::shared::{
        htmx_forms::{is_from_htmx, refused},
        member_visit::render_page,
    },
};

/// What a refused action says under the title of its page.
const FAILED: &str = "pages/dashboard/integrations/_failed_action.html";

/// Why the form of a window is refused: it goes under the title of the page, where the
/// form aims, and the window stays as it is. Sent without htmx, `back` is opened again.
async fn say_failed_action(
    request: Page,
    failure: Failure,
    back: &str,
) -> Result<Response, Failure> {
    let why = match &failure {
        Failure::Refused(_, said) => said["error"].as_str().map(str::to_string),
        _ => None,
    };
    match why {
        Some(why) if is_from_htmx(&request.headers) => {
            Ok(render_page(request, FAILED, None, "why", &why))
        }
        _ => Ok(refused(&request, failure, back).await),
    }
}
