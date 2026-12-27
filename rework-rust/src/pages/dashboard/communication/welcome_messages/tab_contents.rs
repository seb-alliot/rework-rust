//! What each tab shows, read when it is opened.
use runique::prelude::*;

use super::{
    Tab, WelcomePage,
    answer::{Experiments, MessagesAnswer, ShieldAnswer, ThreadAnswer},
    appearance, auto_roles, experiments, messages,
    role_menus::RoleMenus,
    thread,
};
use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_core::access::Own;
use guild_raid_protection as raid_protection;
use guild_welcome as welcome;
use guild_welcome_experiments as welcome_experiments;
use tools::{answers::route_answers::read_answer, page::page_links::link_to};

/// Each leaves its tab empty when the bot doesn't answer.
impl WelcomePage {
    pub(super) async fn fill_message(
        &mut self,
        engine: &AEngine,
        visit: &Visit,
        tab: Tab,
    ) -> Result<(), Failure> {
        let (saved, channels) = tokio::join!(
            read_answer::<MessagesAnswer>(welcome::messages::read(
                visit.engine(),
                visit.member.clone(),
            )),
            server_choices::writable_channels(visit),
        );
        let channels = channels.unwrap_or_default();
        let Some(MessagesAnswer { config }) = saved else {
            return Ok(());
        };
        self.message = Some(match tab {
            Tab::Departure => messages::departure(config, channels),
            Tab::Boost => messages::boost(config, channels),
            _ => {
                // After the answer above, which writes the settings of a server that has none.
                let look = appearance::load(&engine.db, visit.guild_id()).await?;
                messages::arrival_message(config, channels, look)
            }
        });
        Ok(())
    }

    pub(super) async fn fill_auto_roles(&mut self, visit: &Visit) {
        let (saved, shield, roles) = tokio::join!(
            read_answer::<MessagesAnswer>(welcome::messages::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<ShieldAnswer>(raid_protection::settings::read(
                visit.engine(),
                Own(visit.member.clone())
            )),
            server_choices::roles(visit),
        );
        let shield = shield.and_then(|shield| shield.config);
        self.auto_roles =
            saved.map(|saved| auto_roles::load(saved.config, shield, roles.unwrap_or_default()));
    }

    pub(super) async fn fill_thread(
        &mut self,
        engine: &AEngine,
        visit: &Visit,
    ) -> Result<(), Failure> {
        let (saved, channels, roles) = tokio::join!(
            read_answer::<ThreadAnswer>(welcome::thread::read(
                visit.engine(),
                visit.member.clone(),
            )),
            server_choices::writable_channels(visit),
            server_choices::roles(visit),
        );
        let role_menus = RoleMenus::of(&engine.db, visit.guild_id()).await?;
        self.thread = saved.map(|saved| {
            let (channels, roles) = (channels.unwrap_or_default(), roles.unwrap_or_default());
            thread::load(visit, saved.config, channels, roles, role_menus)
        });
        Ok(())
    }

    pub(super) async fn fill_experiments(
        &mut self,
        engine: &AEngine,
        visit: &Visit,
        base: &str,
        opened_results: Option<&str>,
    ) -> Result<(), Failure> {
        let listed = read_answer::<Experiments>(welcome_experiments::read(
            visit.engine(),
            visit.member.clone(),
        ));
        if let Some(listed) = listed.await {
            let zone = visit.timezone(engine).await?;
            let end = Tab::Experiments.end();
            let here = link_to(visit.guild_id(), &format!("{base}{end}"));
            let shown = experiments::load(visit, listed, &zone, &here, opened_results);
            self.experiments = Some(shown.await);
        }
        Ok(())
    }
}
