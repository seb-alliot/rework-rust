//! Where htmx puts an answer, when it isn't where the page said, and the address the
//! browser shows then. With `htmx_forms.rs`, the only files that write its headers.
use runique::prelude::*;

/// Puts `answer` in `place`, a selector, the way the page asked for.
pub fn placed_in(place: &'static str, answer: Response) -> Response {
    with_header(answer, "hx-retarget", place)
}

/// Puts `answer` instead of `place`.
pub fn in_place_of(place: &'static str, answer: Response) -> Response {
    with_header(placed_in(place, answer), "hx-reswap", "outerHTML show:none")
}

/// Fills `place` with `answer`.
pub fn filling(place: &'static str, answer: Response) -> Response {
    with_header(placed_in(place, answer), "hx-reswap", "innerHTML")
}

/// Puts instead of `place` the one `answer` has.
pub fn all_of(place: &'static str, answer: Response) -> Response {
    with_header(placed_in(place, answer), "hx-reselect", place)
}

/// `answer`, which shows the page at `address`: going back leads to the one before.
pub fn opened_at(address: &str, mut answer: Response) -> Response {
    if let Ok(address) = HeaderValue::from_str(address) {
        answer.headers_mut().insert("hx-push-url", address);
    }
    answer
}

/// The page is read again, all of it.
pub fn page_again() -> Response {
    let nothing = StatusCode::NO_CONTENT.into_response();
    with_header(nothing, "hx-refresh", "true")
}

/// The part of the page htmx asks for, by its `id`.
pub fn asked_part(headers: &HeaderMap) -> Option<&str> {
    headers.get("hx-target")?.to_str().ok()
}

fn with_header(mut answer: Response, name: &'static str, value: &'static str) -> Response {
    let value = HeaderValue::from_static(value);
    answer.headers_mut().insert(name, value);
    answer
}
