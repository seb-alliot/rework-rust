//! The settings of the site, and what fills it by itself. The bot writes them.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::{
    once_each,
    settings_parts::{ON, field_text, id_sent, ids_sent, several_ids, toggle, toggles_sent},
};

/// The address as the page showed it.
const SAVED_SLUG: &str = "savedSlug";
/// The sections the page showed the writers and the announcements of: `wiki blog`.
const SECTIONS: &str = "sections";
const SITE_TOGGLES: [&str; 2] = ["heroPulse", "legacyRedirect"];
const COMMENTS: &str = "commentsByDefault";
const REWARDS: &str = "rewards";
/// By section: who writes it, and where its publications are announced.
const WRITING: [(&str, &str, &str); 2] = [
    ("wiki", "wikiEditorRoleIds", "wikiAnnounceChannelId"),
    ("blog", "blogEditorRoleIds", "blogAnnounceChannelId"),
];

/// What the automatic site starts with, as the bot's `DEFAULT_SITE_AUTO`.
pub const USUAL_TAG: &str = "annonce";
pub const USUAL_SHORTEST: i64 = 80;
pub const USUAL_WEEKDAY: i64 = 1;
pub const USUAL_HOUR: i64 = 9;
const LONGEST_TAG: usize = 30;
pub const MOST_ANNOUNCED_CHANNELS: usize = 10;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct SiteSettings {
    pub form: Forms,
}

/// What fills the site by itself: announcements, pages of the modules, weekly summary.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct AutomaticSite {
    pub form: Forms,
}

impl SiteSettings {
    pub const NAME: &'static str = "site_settings";

    /// Only what the page showed: the bot keeps the rest.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut settings = toggles_sent(form, &SITE_TOGGLES);
        let mut body = Map::new();
        for name in ["name", "tagline"] {
            body.insert(name.to_string(), id_sent(form, name));
        }
        let slug = field_text(form, "slug");
        if slug != field_text(form, SAVED_SLUG) {
            body.insert("slug".to_string(), json!(slug));
        }
        let shown: Vec<&str> = field_text(form, SECTIONS).split(' ').collect();
        for (section, editors, channel) in WRITING {
            if shown.contains(&section) {
                body.insert(editors.to_string(), json!(ids_sent(form, editors)));
                body.insert(channel.to_string(), id_sent(form, channel));
            }
        }
        if shown.contains(&"blog") {
            settings.extend(toggles_sent(form, &[COMMENTS]));
        }
        body.insert("settings".to_string(), Value::Object(settings));
        let enabled = field_text(form, REWARDS) == ON;
        body.insert(REWARDS.to_string(), json!({ "enabled": enabled }));
        Value::Object(body)
    }
}

impl AutomaticSite {
    pub const NAME: &'static str = "automatic_site";

    /// As the bot's `normalizeSiteAuto`: it saves what it is sent.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let is_on = |name: &str| field_text(form, name) == ON;
        let mut channels = once_each(ids_sent(form, "channelIds"));
        channels.truncate(MOST_ANNOUNCED_CHANNELS);
        let tag = Some(tag_of(field_text(form, "tag"))).filter(|tag| !tag.is_empty());
        let auto = json!({
            "announcements": {
                "enabled": is_on("announcements"),
                "channelIds": channels,
                "tag": tag.unwrap_or_else(|| USUAL_TAG.to_string()),
                "minLength": field_number_within(form, "minLength", 0, 2000, USUAL_SHORTEST),
            },
            "modulePages": { "enabled": is_on("modulePages") },
            "weeklySummary": {
                "enabled": is_on("weeklySummary"),
                "weekday": field_number_within(form, "weekday", 0, 6, USUAL_WEEKDAY),
                "hour": field_number_within(form, "hour", 0, 23, USUAL_HOUR),
            },
        });
        json!({ "settings": { "auto": auto } })
    }
}

/// The whole number `name` holds, `usual` without any.
fn field_number_within(form: &Forms, name: &str, least: i64, most: i64, usual: i64) -> i64 {
    let number = field_text(form, name).parse::<f64>().ok();
    number
        .filter(|number| number.is_finite())
        .map_or(usual, |number| (number.round() as i64).clamp(least, most))
}

/// A tag as the bot keeps it: lower case, its other characters as dashes.
pub fn tag_of(written: &str) -> String {
    let mut tag = String::new();
    let mut is_replaced = false;
    for character in written.trim().to_lowercase().chars() {
        let is_kept = character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || character == '-'
            || ('à'..='ÿ').contains(&character);
        if is_kept {
            tag.push(character);
        } else if !is_replaced {
            tag.push('-');
        }
        is_replaced = !is_kept;
    }
    tag.trim_matches('-').chars().take(LONGEST_TAG).collect()
}

impl FormAccess for SiteSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in ["slug", SAVED_SLUG, "name", "tagline", SECTIONS] {
            form.field(&TextField::plaintext(name));
        }
        for name in SITE_TOGGLES.into_iter().chain([COMMENTS, REWARDS]) {
            toggle(form, name);
        }
        for (_, editors, channel) in WRITING {
            several_ids(form, editors);
            form.field(&TextField::plaintext(channel));
        }
    }
}

impl FormAccess for AutomaticSite {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["tag", "minLength", "weekday", "hour"] {
            form.field(&TextField::plaintext(name));
        }
        for name in ["announcements", "modulePages", "weeklySummary"] {
            toggle(form, name);
        }
        several_ids(form, "channelIds");
    }
}

impl RuniqueForm for SiteSettings {}
impl RuniqueForm for AutomaticSite {}
