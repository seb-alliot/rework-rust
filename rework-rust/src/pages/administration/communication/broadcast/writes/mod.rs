//! What `/admin/broadcast` changes. The bot sends the announcements and makes the
//! servers follow the source; the history, the templates and the pictures are ours.
mod draft;
mod kept;
mod servers;
mod source;

use runique::{http::request::Request as Page, prelude::*};

use super::{PATH, broadcast};
use administration_frame::{
    visit::Visit,
    writes::{Written, drawn_again},
};
pub use draft::{save_template, send, simulate};
pub use kept::{cancel, remove, remove_picture, remove_template};
pub use servers::{choose_channel, follow};
pub use source::{clear_source, follow_all, save_source};

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| broadcast(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
