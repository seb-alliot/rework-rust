//! The event a page is about.
use runique::http::request::Request as Page;

/// The event of the address; `None` for what can't be a part of one.
pub fn event_in(request: &Page) -> Option<String> {
    let id = request.get_path("event_id")?;
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    (!id.is_empty() && id.chars().all(is_plain)).then(|| id.to_string())
}
