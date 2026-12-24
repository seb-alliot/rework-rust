//! `POST /api/admin/guilds/{guild_id}/access/extend`: extends a server's access
//! (`administration::servers::access::extend`). The route adds `minutes` to the
//! current end; the column keeps what is left until the new one.
use runique::{prelude::*, translation::tf};

use super::server_access::{MOST_MINUTES, kind_in};
use crate::{
    entities::guild,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

/// By hand: `minutes`, which no column holds.
#[form(schema = guild, fields = [access_type])]
pub struct AccessExtension;

impl AccessExtension {
    pub const NAME: &'static str = "access_extension";
}

#[async_trait]
impl RuniqueForm for AccessExtension {
    /// Without a kind of access, the server keeps its own.
    fn customize(form: &mut Forms) {
        let why = tf("api.access_minutes_invalid", &[MOST_MINUTES]);
        let mut minutes = NumericField::integer("minutes")
            .min(1.0, &why)
            .max(f64::from(MOST_MINUTES), &why);
        minutes.set_required(true, Some(&why));
        form.field(&minutes);
        form.field_required("access_type", false);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        if name != "access_type" || sent.is_empty() {
            return true;
        }
        let Some(kind) = kind_in(sent) else {
            return refuse(self.forms_mut(), name, "api.access_type_invalid");
        };
        self.add_value(name, kind);
        true
    }
}
