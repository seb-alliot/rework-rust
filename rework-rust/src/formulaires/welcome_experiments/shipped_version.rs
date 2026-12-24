//! `POST /api/dashboard/guilds/{guild_id}/welcome-experiments/{experiment_id}/ship`:
//! the version that becomes the server's welcome
//! (`guild::welcome_experiments::ship`, which looks for it among those of the
//! test, and gives `status` and `stopped_at`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::welcome_experiment,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

#[form(schema = welcome_experiment, fields = [winner_key])]
pub struct ShippedVersion;

impl ShippedVersion {
    pub const NAME: &'static str = "experiment";
}

impl RuniqueForm for ShippedVersion {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "winner_key", "variantKey");
        if let Some(version) = form.field_mut("winner_key") {
            let why = t("api.welcome_test_version_unknown");
            version.set_required(true, Some(why.as_ref()));
        }
    }
}
