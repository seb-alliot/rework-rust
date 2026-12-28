//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*, success};

use super::{Asked, PART, PATH, SAVED, Section, TEMPLATE, page_texts::TEXTS, saved_settings};
use crate::{
    access_rights::AccessRights,
    answer::{Features, McpKey, Roles},
    channels_and_roles::ChannelsAndRoles,
    member_file_tabs::{Layouts, MemberFileTabs},
    overview::Overview,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_management_center::{AccessRules, MemberFileRule, SectionLine};
use forms_server_modules::AppliedModules;
use forms_server_settings::{BotLanguage, GeneralSettings, TimeZone};
use guild_core::{access::Own, notifications::feature_settings};
use guild_mcp_keys as mcp_keys;
use guild_members::member_file::sheet_layout;
use page_modules::{PresetButton, presets};
use state_answer::read_state;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    forms::htmx_forms::{is_from_htmx, moved_to, saved_form},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/dashboard/configuration/management_center.html` shows: one
/// section at a time.
#[derive(Serialize)]
struct ManagementCenterPage {
    may_manage: bool,
    tabs: Vec<PageTab>,
    forms: PageForms,
    /// Asked before another form is sent, which draws this one again.
    unsaved: String,
    address: String,
    search: String,
    /// The bot didn't answer.
    is_unavailable: bool,
    overview: Option<Overview>,
    channels: Option<ChannelsAndRoles>,
    access: Option<AccessRights>,
    presets: Vec<PresetButton>,
    member_file: Option<MemberFileTabs>,
    /// The bot keeps its rules for the administrators.
    is_member_file_closed: bool,
    text: &'static Texts,
}

impl ManagementCenterPage {
    /// Reads what `section` shows; `None` for a server the database doesn't know.
    async fn fill(
        &mut self,
        engine: &AEngine,
        visit: &Visit,
        state: &page_frame::Overview,
        section: Section,
        asked: &Asked,
    ) -> Result<Option<()>, Failure> {
        let id = visit.guild_id();
        match section {
            Section::Apercu | Section::Salons => {
                let (settings, features) = tokio::join!(
                    saved_settings::read(engine, id),
                    read_answer::<Features>(feature_settings::read(
                        visit.engine(),
                        visit.member.clone()
                    )),
                );
                let Some(settings) = settings? else {
                    return Ok(None);
                };
                // What the bot doesn't answer leaves the server's own settings.
                self.is_unavailable = features.is_none();
                let features = features.map_or_else(Vec::new, |answer| answer.features);
                if section == Section::Apercu {
                    self.overview = Some(Overview::of(id, &features, &state.modules, &settings));
                } else {
                    self.channels = Some(
                        Box::pin(ChannelsAndRoles::of(
                            visit, state, &features, settings, asked,
                        ))
                        .await,
                    );
                }
            }
            Section::Acces => {
                let (features, roles, keys) = tokio::join!(
                    read_answer::<Features>(feature_settings::read(
                        visit.engine(),
                        visit.member.clone()
                    )),
                    read_state::<Roles>(visit),
                    read_answer::<Vec<McpKey>>(mcp_keys::read(
                        visit.engine(),
                        visit.member.clone()
                    )),
                );
                match features.zip(roles) {
                    Some((answer, roles)) => {
                        self.presets =
                            presets("mgmt_preset_confirm_title", "mgmt_preset_confirm_desc");
                        self.access = Some(AccessRights::of(
                            id,
                            &answer.features,
                            &state.modules,
                            roles,
                            keys.unwrap_or_default(),
                            asked,
                        ));
                    }
                    None => self.is_unavailable = true,
                }
            }
            Section::FicheMembre => match read_answer::<Layouts>(sheet_layout::read(
                visit.engine(),
                Own(visit.member.clone()),
            ))
            .await
            {
                Some(layouts) => {
                    self.member_file = MemberFileTabs::of(visit, layouts, asked).await;
                    self.is_member_file_closed = self.member_file.is_none();
                }
                None => self.is_unavailable = true,
            },
        }
        Ok(Some(()))
    }
}

/// The forms of all the sections, and where they are sent.
#[derive(Serialize)]
struct PageForms {
    language: BotLanguage,
    language_address: String,
    timezone: TimeZone,
    timezone_address: String,
    settings: GeneralSettings,
    settings_address: String,
    section: SectionLine,
    section_address: String,
    rights: AccessRules,
    rights_address: String,
    preset: AppliedModules,
    preset_address: String,
    rule: MemberFileRule,
}

impl PageForms {
    pub(super) fn of(request: &Page, guild_id: &str, asked: &Asked) -> Self {
        let to = |what: &str| asked.sent_to(guild_id, what);
        Self {
            language: request.form(BotLanguage::NAME),
            language_address: to("language"),
            timezone: request.form(TimeZone::NAME),
            timezone_address: to("timezone"),
            settings: request.form(GeneralSettings::NAME),
            settings_address: to("settings"),
            section: request.form(SectionLine::NAME),
            section_address: to("section"),
            rights: request.form(AccessRules::NAME),
            rights_address: to("rights"),
            preset: request.form(AppliedModules::NAME),
            preset_address: to("preset"),
            rule: request.form(MemberFileRule::NAME),
        }
    }
}

/// The page as it is once something was written.
pub(super) async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    section: Section,
    asked: &Asked,
) -> Result<Response, Failure> {
    let address = asked.address(section, visit.guild_id());
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text(SAVED));
        return Ok(Redirect::to(&address).into_response());
    }
    let part = Box::pin(show(engine, visit, request, section, asked)).await?;
    Ok(saved_form(moved_to(part, &address)))
}

/// The page, or its part for htmx.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    section: Section,
    asked: &Asked,
) -> Result<Response, Failure> {
    let may_manage = visit.member.access.can_manage_settings();
    let is_part = may_manage && is_from_htmx(&request.headers);
    let loaded = if is_part {
        let state = page_frame::load_state(engine, &visit.member).await?;
        state.map(|state| (None, state))
    } else {
        let loaded = page_frame::load(engine, &visit.member, PATH).await?;
        loaded.map(|(shell, state)| (Some(shell), state))
    };
    let Some((shell, state)) = loaded else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let mut page = ManagementCenterPage {
        may_manage,
        forms: PageForms::of(&request, id, asked),
        unsaved: text_with("banner_unsaved_desc", &[("page", &text("mgmt_page_title"))]),
        address: section.address(id),
        search: asked.q.clone(),
        tabs: Section::ALL
            .iter()
            .map(|(tab, name, icon)| PageTab {
                label: text(name),
                icon,
                href: tab.address(id),
                active: *tab == section,
            })
            .collect(),
        is_unavailable: false,
        overview: None,
        channels: None,
        access: None,
        presets: Vec::new(),
        member_file: None,
        is_member_file_closed: false,
        text: kept_texts(TEXTS),
    };
    if may_manage {
        let filled = Box::pin(page.fill(engine, visit, &state, section, asked)).await?;
        if filled.is_none() {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
    }
    Ok(render_page(
        request,
        if is_part { PART } else { TEMPLATE },
        shell.as_ref(),
        "management",
        &page,
    ))
}
