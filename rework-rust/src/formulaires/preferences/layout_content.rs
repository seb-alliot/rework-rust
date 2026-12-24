//! What a layout kept under a name holds, whether it is the member's own or
//! someone else's.
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use crate::{
    common::sent_values::is_truthy,
    formulaires::shared::{leave_labels_to_page, refuse},
};

const INCOMPLETE: &str = "api.preset_incomplete";

pub fn customize(form: &mut Forms) {
    leave_labels_to_page(form);
    for name in ["name", "layout"] {
        if let Some(field) = form.field_mut(name) {
            field.set_required(true, Some(t(INCOMPLETE).as_ref()));
        }
    }
}

/// `clean_field` for `layout`: what counts for nothing isn't one.
pub fn clean_layout(form: &mut impl RuniqueForm) -> bool {
    let layout = form.cleaned::<Value>("layout");
    layout.is_some_and(|layout| is_truthy(&layout))
        || refuse(form.forms_mut(), "layout", INCOMPLETE)
}
