//! The channels of the tickets, made as their own page makes them, and their panel.
use runique::{prelude::*, translation::t};

use super::Laying;
use base_web::response::Failure;
use entities_servers::guild;
use guild_core::provisioning::UnderWay;
use guild_tickets::{
    cycle::NotDone,
    panel::{provision, send_panel},
};

/// The names of the module, and those of the plan.
const KEYS: [(&str, &str); 3] = [
    ("category", "tickets.category"),
    ("panelChannel", "tickets.panel"),
    ("logChannel", "tickets.logs"),
];

impl Laying<'_> {
    pub(super) async fn make_tickets(&mut self) -> Result<(), Failure> {
        if !self.has("tickets.category") {
            return Ok(());
        }
        self.check_still_allowed().await?;
        self.choose_known_channels().await?;
        // That of the page too: both at once would make two sets of channels.
        let under_way = UnderWay::start(&format!("tickets:{}", self.guild_id()));
        let _under_way = under_way.ok_or_else(|| {
            let why = t("api.ticket_setup_under_way");
            Failure::refused(StatusCode::CONFLICT, &why)
        })?;
        let done = provision(
            &self.engine.db,
            self.guild_id(),
            &self.asked.lang,
            &self.asked.reason,
            self.member_role.as_deref(),
        )
        .await;
        for item in done.items {
            if let Some(&(_, key)) = KEYS.iter().find(|(name, _)| *name == item.key) {
                self.write_down(key, &item.id, &item.name, item.created)
                    .await;
            }
        }
        if let Some(why) = done.failure {
            return Err(stopped(why));
        }
        // Even in a channel already there: it replaces the panel of Kotbo, if any.
        send_panel(self.engine, self.guild_id(), None)
            .await
            .map_err(stopped)?;
        self.laid.panel_sent = true;
        Ok(())
    }

    /// The module only looks at its settings: what the staff pointed out goes there, or it
    /// would be made twice.
    async fn choose_known_channels(&self) -> Result<(), Failure> {
        let known = |chosen: &Option<String>, key: &str| match chosen.as_deref() {
            None | Some("") => match self.known.get(key) {
                Some(id) => Set(Some(id.clone())),
                None => NotSet,
            },
            Some(_) => NotSet,
        };
        let settings = &self.settings;
        let changes = guild::ActiveModel {
            ticket_category_id: known(&settings.ticket_category_id, "tickets.category"),
            ticket_channel_id: known(&settings.ticket_channel_id, "tickets.panel"),
            ticket_log_channel_id: known(&settings.ticket_log_channel_id, "tickets.logs"),
            ..Default::default()
        };
        Ok(self.save(changes).await?)
    }
}

fn stopped(why: NotDone) -> Failure {
    let why = match why {
        NotDone::Refused(why) => why,
        NotDone::Failed(why) => {
            tracing::error!(%why, "tickets non mis en place");
            t("api.unexpected_error").into_owned()
        }
    };
    Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
}
