//! The forms htmx sends: what the pages answer them. Their other half is
//! `static/js/shared/swapped_forms.js`.
use runique::prelude::*;

/// Whether htmx asks: it takes the form alone, where the browser takes a page.
pub fn is_from_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request")
}

/// `fragment`, the form as it is once saved. The page then says the
/// `data-saved` of the form that was sent.
pub fn saved(mut fragment: Response) -> Response {
    fragment
        .headers_mut()
        .insert("hx-trigger", HeaderValue::from_static("kotbo:saved"));
    fragment
}

/// Tells `forms` that the row its `save` changes is the one of the server
/// `guild_id`, whose key is the column `guild_id`.
///
/// `save` looks for the key in the address, under `{<form name>_guild_id}`. The
/// address calls it `{guild_id}`, the name the access gate reads: the server
/// given here is the one the member was let in.
pub fn save_in_row_of_server(forms: &mut Forms, form_name: &str, guild_id: &str) {
    let row = StrMap::from([(format!("{form_name}_guild_id"), guild_id.to_string())]);
    forms.set_path_params(&row);
}
