//! The settings of the site, as `SiteSettings.svelte` and
//! `SiteAutoSettings.svelte`: address, name and tagline, what fills the site by
//! itself, who writes the wiki and the blog without the dashboard, where
//! publications are announced, the rewards, and deleting the site.
mod automatic;

use runique::prelude::{Serialize, serde_json::Value};

use crate::saved::{CatalogAnswer, Site, SiteState};
use automatic::{Auto, Picked, announce_channels, auto, roles};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// What `components/site/settings.html` shows.
#[derive(Serialize)]
pub struct Settings {
    identity: Identity,
    auto: Auto,
    /// None when neither the wiki nor the blog is on.
    writing: Option<Writing>,
    rewards_are_on: bool,
    deletion: Deletion,
}

#[derive(Serialize)]
struct Identity {
    slug: String,
    base_url: String,
    name: String,
    /// The name of the server, taken when the site has none.
    usual_name: String,
    tagline: String,
    shows_pulse: bool,
    redirects_old_links: bool,
    /// `{old}` and `{next}` are filled by the script.
    slug_question: String,
}

/// Who writes, and where publications are announced.
#[derive(Serialize)]
struct Writing {
    wiki: Option<Section>,
    blog: Option<Section>,
    opens_comments: bool,
    /// `wiki blog`: those shown, the only ones the form changes.
    sections: String,
}

/// The wiki or the blog.
#[derive(Serialize)]
struct Section {
    editors: Vec<Picked>,
    channels: Vec<Picked>,
}

#[derive(Serialize)]
struct Deletion {
    slug: String,
    hint: String,
    question: String,
}

/// The settings tab of `site`, with the roles and channels of `catalog`.
pub fn settings(state: &SiteState, site: &Site, catalog: Option<CatalogAnswer>) -> Settings {
    let catalog = catalog.unwrap_or_default();
    let section = |is_on: bool, editors: &[String], channel: Option<&String>| {
        is_on.then(|| Section {
            editors: roles(&catalog.roles, editors),
            channels: announce_channels(&catalog.channels, channel),
        })
    };
    let wiki = section(
        state.modules.site_wiki,
        &site.wiki_editor_role_ids,
        site.wiki_announce_channel_id.as_ref(),
    );
    let blog = section(
        state.modules.site_blog,
        &site.blog_editor_role_ids,
        site.blog_announce_channel_id.as_ref(),
    );
    Settings {
        identity: Identity {
            slug: site.slug.clone(),
            base_url: state.base_url.clone(),
            name: site.name.clone().unwrap_or_default(),
            usual_name: state
                .guild
                .as_ref()
                .map(|server| server.name.clone())
                .unwrap_or_default(),
            tagline: site.tagline.clone().unwrap_or_default(),
            shows_pulse: site.settings.is_not_off("heroPulse"),
            redirects_old_links: site.settings.is_not_off("legacyRedirect"),
            slug_question: format!(
                "{}\n\n{}",
                text("ste_slug_change_title"),
                text_with(
                    "ste_slug_change_confirm",
                    &[("old", "{old}"), ("next", "{next}")]
                )
            ),
        },
        auto: auto(site.settings.auto(), &catalog.channels),
        writing: (wiki.is_some() || blog.is_some()).then(|| Writing {
            sections: [("wiki", wiki.is_some()), ("blog", blog.is_some())]
                .into_iter()
                .filter_map(|(section, is_on)| is_on.then_some(section))
                .collect::<Vec<_>>()
                .join(" "),
            wiki,
            blog,
            opens_comments: site.settings.is_not_off("commentsByDefault"),
        }),
        rewards_are_on: site.rewards.get("enabled") != Some(&Value::Bool(false)),
        deletion: deletion(state, site),
    }
}

fn deletion(state: &SiteState, site: &Site) -> Deletion {
    let published = state
        .pages
        .iter()
        .filter(|page| page.published_at.is_some())
        .count();
    let mut question = vec![
        text("ste_delete_site_title"),
        String::new(),
        text("ste_delete_site_confirm"),
        String::new(),
        format!(
            "• {}",
            text_with(
                "ste_delete_site_impact_pages",
                &[
                    ("n", &number(state.pages.len() as i64)),
                    ("published", &number(published as i64)),
                ],
            )
        ),
    ];
    if site.published {
        let url = format!("{}{}", state.base_url, site.slug);
        question.push(format!(
            "• {}",
            text_with("ste_delete_site_impact_url", &[("url", &url)])
        ));
    }
    Deletion {
        slug: site.slug.clone(),
        hint: text_with("ste_delete_site_type", &[("slug", &site.slug)]),
        question: question.join("\n"),
    }
}
