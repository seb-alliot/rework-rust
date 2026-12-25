//! `/dashboard/{guild_id}/management`: the settings the whole server shares. An
//! overview, the channels and roles, who may use what, and the member's file,
//! one address each.
mod access_rights;
mod answer;
mod channels_and_roles;
mod feature_groups;
mod member_file_tabs;
mod member_file_writes;
pub mod overview;
mod page_content;
mod page_texts;
mod routes;
pub mod saved_settings;
mod writes;

use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::*,
};

use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use page_content::{show, show_page_again};
use tools::page::page_links::link_to;

pub use self::{
    member_file_writes::change_member_file,
    writes::{
        apply_preset, save_language, save_rights, save_section, save_settings, save_timezone,
    },
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/management_center.html";

/// The same without its title: what htmx swaps.
const PART: &str = "pages/dashboard/configuration/_management_center_content.html";

const PATH: &str = "/management";

/// Said once a form is saved.
const SAVED: &str = "nset_saved";

/// Named as the Svelte dashboard's addresses.
#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum Section {
    /// Under the page's own address.
    #[default]
    Apercu,
    Salons,
    Acces,
    FicheMembre,
}

impl Section {
    /// Their name and icon.
    const ALL: [(Self, &str, &str); 4] = [
        (Self::Apercu, "mgmt_nav_overview", "layout-grid"),
        (Self::Salons, "mgmt_tab_channels_roles", "hash"),
        (Self::Acces, "mgmt_nav_access", "lock"),
        (Self::FicheMembre, "mcl_nav", "user"),
    ];

    fn address(self, guild_id: &str) -> String {
        link_to(
            guild_id,
            match self {
                Self::Apercu => PATH,
                Self::Salons => "/management/salons",
                Self::Acces => "/management/acces",
                Self::FicheMembre => "/management/fiche-membre",
            },
        )
    }

    /// The same with what it shows opened; the empty values are left out.
    fn opening(self, guild_id: &str, asked: &[(&str, &str)]) -> String {
        with_query(self.address(guild_id), asked)
    }
}

fn with_query(address: String, asked: &[(&str, &str)]) -> String {
    let asked: Vec<_> = asked
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
        .collect();
    if asked.is_empty() {
        address
    } else {
        format!("{address}?{}", asked.join("&"))
    }
}

/// The end of the address, absent from the page's own.
#[derive(Deserialize)]
pub struct Place {
    #[serde(default)]
    section: Section,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    q: String,
    /// The section of the dashboard whose settings or rights are opened.
    feature: Option<String>,
    /// The rights by role instead of by section, and whose are opened.
    view: String,
    holder: Option<String>,
    /// The rule of the member's file, and the role that previews it.
    rule: Option<String>,
    preview: Option<String>,
    /// The rule an arrow moves.
    moved: Option<usize>,
}

impl Asked {
    /// What keeps the page as it is, in an address.
    fn query(&self) -> [(&str, &str); 5] {
        fn of(value: &Option<String>) -> &str {
            value.as_deref().unwrap_or_default()
        }
        [
            ("view", &self.view),
            ("q", &self.q),
            ("feature", of(&self.feature)),
            ("holder", of(&self.holder)),
            ("rule", of(&self.rule)),
        ]
    }

    fn address(&self, section: Section, guild_id: &str) -> String {
        section.opening(guild_id, &self.query())
    }

    /// Where a form of the page is sent: `what`, under the page's own address.
    fn sent_to(&self, guild_id: &str, what: &str) -> String {
        with_query(format!("{}/{what}", link_to(guild_id, PATH)), &self.query())
    }

    fn opened_rule(&self) -> Option<usize> {
        self.rule.as_deref()?.parse().ok()
    }
}

pub async fn management_center(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Place>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let section = place.map_or(Section::default(), |Path(place)| place.section);
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, section, &asked).await
}

/// Why one of our routes refused, for a button.
fn refusal(why: String) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}
