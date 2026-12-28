//! `/dashboard/{guild_id}/channel-health/config`: the form of the settings, and
//! what saves it.
use runique::{http::request::Request as Page, prelude::*, success};

use super::Tab;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit, render_page},
    server_choices::writable_channels,
};
use entities_channels::channel_health_config as config;
use forms_channels_management::ChannelHealthSettings;
use guild_channels::health::channel_health::{Doing, enter};
use tools::{
    forms::{
        form_choices::with_missing_choices,
        htmx_forms::{is_from_htmx, save_in_row_of_server, saved_form},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const FRAGMENT: &str = "pages/dashboard/configuration/_channel_health_form.html";
/// What the templates call the form.
pub(super) const SETTINGS_FORM: &str = "health_form";

const TEXTS: &[&str] = &[
    "channel_health_config_heading",
    "channel_health_config_saved_toast",
    "channel_health_field_excluded_channels_help",
    "channel_health_init_config_btn",
    "channel_health_not_configured_desc",
    "channel_health_section_digest",
    "channel_health_section_excluded",
    "channel_health_section_overload",
    "channel_health_section_underuse",
    "common_save",
];

/// What `_channel_health_form.html` shows.
#[derive(Serialize)]
pub(super) struct SettingsForm {
    form: ChannelHealthSettings,
    /// Never saved: the fields are those of the advised preset.
    is_new: bool,
    action: String,
    text: &'static Texts,
}

impl SettingsForm {
    /// The form as it was sent, or else as it was last saved.
    pub(super) async fn of(request: &Page, visit: &Visit) -> Result<Self, DbErr> {
        let guild_id = visit.guild_id();
        let (row, channels) = tokio::join!(
            search!(config::Entity => GuildId eq guild_id).first(request.db()),
            writable_channels(visit),
        );
        let row = row?;
        let excluded: Vec<_> = row
            .iter()
            .flat_map(|row| row.excluded_channel_ids.iter().flatten())
            .cloned()
            .map(Some)
            .collect();
        let channels = channels.unwrap_or_default();
        let channels = with_missing_choices(channels, &excluded.iter().collect::<Vec<_>>(), "");

        let mut form = match &row {
            Some(row) => {
                ChannelHealthSettings::from_model(request, ChannelHealthSettings::NAME, row)
            }
            None => request.form(ChannelHealthSettings::NAME),
        };
        form.offer(channels.into_iter().map(|c| (c.id, c.name)).collect());
        if !form.is_submitted() {
            match &row {
                // No column has this field's name: it takes the saved list.
                Some(row) => {
                    let excluded = row.excluded_channel_ids.as_deref().unwrap_or_default();
                    form.add_value(ChannelHealthSettings::EXCLUDED, &excluded.join(","));
                }
                None => form.show_never_saved(),
            }
        }
        Ok(Self {
            form,
            is_new: row.is_none(),
            action: link_to(guild_id, &Tab::Config.path()),
            text: kept_texts(TEXTS),
        })
    }

    /// Saves what was sent; `false` when it is refused, the form then says why.
    async fn save(mut self, request: &Page, guild_id: &str) -> Result<(Self, bool), DbErr> {
        save_in_row_of_server(self.form.forms_mut(), ChannelHealthSettings::NAME, guild_id);
        let (form, is_saved) = match ValidationForm::try_form(self.form, request).await {
            Ok(accepted) => {
                let txn = request.db_atomic().await?;
                let row = config::ActiveModel {
                    guild_id: Set(guild_id.to_string()),
                    ..Default::default()
                };
                create_or_change(&txn, row, &[config::Column::GuildId]).await?;
                match Box::pin(accepted.save(&txn)).await {
                    Ok(form) => {
                        txn.commit().await?;
                        (form, true)
                    }
                    Err(form) => (form, false),
                }
            }
            Err(form) => (form, false),
        };
        let shown = Self {
            form,
            is_new: self.is_new && !is_saved,
            action: self.action,
            text: self.text,
        };
        Ok((shown, is_saved))
    }
}

pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    enter(&engine.db, &visit.member, Doing::Writing).await?;
    if request.get_path("tab") != Some("config") {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let sent = SettingsForm::of(&request, &visit).await?;
    let (settings, is_saved) = sent.save(&request, visit.guild_id()).await?;
    if is_saved {
        forget_server_at_once(&engine, visit.guild_id()).await;
    }
    if is_from_htmx(&request.headers) {
        let fragment = render_page(request, FRAGMENT, None, SETTINGS_FORM, &settings);
        return Ok(if is_saved {
            saved_form(fragment)
        } else {
            fragment
        });
    }
    if is_saved {
        success!(request.notices => text("channel_health_config_saved_toast"));
        return Ok(Redirect::to(&settings.action).into_response());
    }
    super::show(&engine, &visit, request, Tab::Config, false, Some(settings)).await
}
