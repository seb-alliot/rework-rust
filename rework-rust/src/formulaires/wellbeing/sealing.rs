//! What the well-being cell writes is sealed before it is kept. The route does
//! it before the validation, with `common::secret_box::seal_wellbeing`: only it
//! knows the file, the case or the server a text is bound to.
use runique::prelude::*;

use crate::formulaires::shared::refuse;

/// `clean_field` for a sealed text: one of the cell is never written in clear.
pub fn clean_sealed(form: &mut impl RuniqueForm, name: &str) -> bool {
    let text = form.cleaned::<String>(name);
    text.is_some_and(|text| text.starts_with("enc:v1:"))
        || refuse(form.forms_mut(), name, "api.encryption_unavailable")
}
