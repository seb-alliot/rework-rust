//! `POST /dashboard/{guild_id}/announcement/thread/save`: the thread opened for a
//! newcomer, the messages sent in it and the choices of its menu, saved together.
use runique::prelude::*;

use super::{
    menu_pages::{self, SentPage},
    not_saved, thread_settings, thread_steps,
};
use entities_servers::{welcome_thread_config, welcome_thread_step};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct WelcomeThread {
    pub form: Forms,
}

/// What the form writes, for one server.
pub struct SentThread {
    pub settings: welcome_thread_config::ActiveModel,
    pub steps: Vec<welcome_thread_step::ActiveModel>,
    pub pages: Vec<SentPage>,
}

impl WelcomeThread {
    pub const NAME: &'static str = "welcome_thread";

    /// The rows of the server `guild_id`, or why they can't be saved. `sent`:
    /// everything the form holds, for the messages and the choices. `channel_link`:
    /// before the id of a channel, the address Discord opens it at.
    pub fn read(
        &self,
        sent: &StrMap,
        channel_link: &str,
        guild_id: &str,
    ) -> Result<SentThread, String> {
        Ok(SentThread {
            settings: thread_settings::row(&self.form, guild_id).ok_or_else(not_saved)?,
            steps: thread_steps::rows(&self.form, sent, guild_id)?,
            pages: menu_pages::rows(&self.form, sent, channel_link, guild_id)?,
        })
    }
}

impl FormAccess for WelcomeThread {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        thread_settings::register(form);
        thread_steps::register(form);
        menu_pages::register(form);
    }
}

impl RuniqueForm for WelcomeThread {}
