//! The language of the server: that of what goes to Discord, which may not be the
//! member's.
use runique::{prelude::*, translation::Lang};

use dashboard_frame::visit::member_visit::Visit;
use guild_core::language;
use tools::answers::route_answers::read_answer;

/// That of a server that hasn't picked one.
pub const USUAL: &str = "fr";

#[derive(Deserialize)]
struct Answer {
    locale: String,
}

#[derive(Clone, Copy)]
pub struct ServerLanguage(Lang);

impl ServerLanguage {
    pub async fn of(visit: &Visit) -> Self {
        let locale = saved_locale(visit).await;
        Self(Lang::from(locale.as_deref().unwrap_or(USUAL)))
    }

    /// The text `name` of the dashboard.
    pub fn text(self, name: &str) -> String {
        self.0.get(&format!("dashboard.{name}")).into_owned()
    }
}

/// What the server has saved, as `fr`; `None` when it couldn't be read.
pub async fn saved_locale(visit: &Visit) -> Option<String> {
    let read = read_answer::<Answer>(language::read(visit.engine(), visit.member.clone()));
    read.await.map(|read| read.locale)
}
