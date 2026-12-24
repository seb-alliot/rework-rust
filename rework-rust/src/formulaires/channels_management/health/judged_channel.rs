//! `POST /dashboard/{guild_id}/channel-health/overview/{change}`: the channel to
//! split or to archive. By hand: the bot changes it on Discord, nothing is saved.
use runique::{prelude::*, translation::t};

use base::common::writing::format::is_discord_id;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct JudgedChannel {
    pub form: Forms,
}

impl JudgedChannel {
    pub const NAME: &'static str = "judged_channel";

    pub fn channel_id(&self) -> String {
        self.cleaned("channel_id").unwrap_or_default()
    }
}

impl FormAccess for JudgedChannel {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        form.field(&HiddenField::new("channel_id"));
    }
}

#[async_trait]
impl RuniqueForm for JudgedChannel {
    async fn clean(&mut self) -> Result<(), StrMap> {
        if is_discord_id(&self.channel_id()) {
            return Ok(());
        }
        let why = t("api.channel_health_invalid").into_owned();
        Err(StrMap::from([("channel_id".to_string(), why)]))
    }
}
