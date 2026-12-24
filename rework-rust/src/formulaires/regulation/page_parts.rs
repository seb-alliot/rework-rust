//! What the page of the rules writes as soon as it is changed: the channel they are
//! published in, their order, and the role of those who accept them.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{id_sent, ids_sent, several_ids};

const CHANNEL: &str = "regulationChannelId";
const ROLE: &str = "regulationRoleId";
const ARTICLES: &str = "articleIds";

/// `POST /dashboard/{guild_id}/regulation/publication/channel`
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RegulationChannel {
    pub form: Forms,
}

/// `POST /dashboard/{guild_id}/regulation/verification/acceptance`
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AcceptanceRole {
    pub form: Forms,
}

/// `POST /dashboard/{guild_id}/regulation/articles/order`
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ArticlesOrder {
    pub form: Forms,
}

impl RegulationChannel {
    pub const NAME: &'static str = "regulation_channel";

    /// What `guild::settings::save_settings` reads.
    pub fn body(&self) -> Value {
        json!({ CHANNEL: id_sent(&self.form, CHANNEL) })
    }
}

impl AcceptanceRole {
    pub const NAME: &'static str = "acceptance_role";

    /// What `guild::settings::save_settings` reads.
    pub fn body(&self) -> Value {
        json!({ ROLE: id_sent(&self.form, ROLE) })
    }
}

impl ArticlesOrder {
    pub const NAME: &'static str = "articles_order";

    /// What `article_changes::reorder` reads.
    pub fn body(&self) -> Value {
        json!({ ARTICLES: ids_sent(&self.form, ARTICLES) })
    }
}

impl FormAccess for RegulationChannel {
    impl_form_access!();

    // Drawn by the page: the list keeps what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(CHANNEL));
    }
}

impl FormAccess for AcceptanceRole {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&TextField::plaintext(ROLE));
    }
}

impl FormAccess for ArticlesOrder {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, ARTICLES);
    }
}

impl RuniqueForm for RegulationChannel {}
impl RuniqueForm for AcceptanceRole {}
impl RuniqueForm for ArticlesOrder {}
