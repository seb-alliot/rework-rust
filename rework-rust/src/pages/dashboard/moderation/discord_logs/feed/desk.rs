//! Who reads the logs, and what they may do of them.
use runique::{http::request::Request as Page, prelude::*, utils::aliases::ADb};

use super::{
    PATH, address::Address, reading::Reader, saved_views::KeptView, server_names::ServerNames,
};
use base_auth::cookies::cookie_value;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{
        page_frame::{self, Overview, Shell},
        page_module::PageModule,
    },
    people::shown_members::MemberFiles,
    visit::member_visit::Visit,
};
use guild_discord_logs::journal::saved_views as kept;
use tools::writing::clock::Clock;

const MODULE: &str = "logs";
/// Whether everything is always unfolded, as the member picked it in this browser.
pub const EXPAND_COOKIE: &str = "kotbo_logs_expand";

pub struct Desk<'a> {
    pub visit: &'a Visit,
    pub db: &'a ADb,
    pub clock: Clock,
    pub is_off: bool,
    pub module: PageModule,
    pub may_configure: bool,
    pub may_transcribe: bool,
    pub are_files_open: bool,
    pub always_expands: bool,
}

impl<'a> Desk<'a> {
    /// With the frame of the page, for a browser; `None` for a server nobody knows.
    pub async fn open(
        engine: &'a AEngine,
        visit: &'a Visit,
        request: &Page,
    ) -> Result<Option<(Option<Shell>, Self)>, Failure> {
        let (shell, zone) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
            visit.timezone(engine),
        );
        let (Some((shell, overview)), zone) = (shell?, zone?) else {
            return Ok(None);
        };
        let desk = Self {
            visit,
            db: &engine.db,
            clock: Clock {
                zone,
                now: Utc::now(),
            },
            is_off: overview.is_off(MODULE),
            module: PageModule::of(&overview, visit.guild_id(), MODULE, PATH),
            may_configure: may_configure(visit, &overview),
            may_transcribe: overview.may_transcribe(visit.member.access),
            are_files_open: MemberFiles::of(visit, &overview).are_open(),
            always_expands: cookie_value(&request.headers, EXPAND_COOKIE) == Some("1"),
        };
        Ok(Some((shell, desk)))
    }

    pub fn guild_id(&self) -> &'a str {
        self.visit.guild_id()
    }

    pub fn reader<'v>(&self, address: &'v Address) -> Reader<'v>
    where
        'a: 'v,
    {
        Reader {
            db: self.db,
            guild_id: self.guild_id(),
            view: &address.view,
            span: address.view.length.period(&self.clock).span(self.clock.now),
            clock: self.clock,
        }
    }

    pub async fn names(&self) -> ServerNames {
        ServerNames::of(self.visit, self.are_files_open).await
    }

    /// The views the member may open, theirs first.
    pub async fn kept_views(&self) -> Result<Vec<KeptView>, DbErr> {
        let user_id = &self.visit.member.session.user_id;
        let views = kept::list(self.db, self.guild_id(), user_id).await?;
        let views = views
            .into_iter()
            .map(|view| KeptView::of(view, &self.clock));
        Ok(views.collect())
    }
}

fn may_configure(visit: &Visit, overview: &Overview) -> bool {
    overview.may_configure(MODULE)
        || overview.may_configure("settings")
        || visit.member.access.can_manage_settings()
}
