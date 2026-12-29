//! Kotbo's own templates, one for each kind of community. Only their home page is needed
//! here: the bot fills the others when a server applies one, from the modules it has on.
// Shared: apps/bot/src/services/site/siteTemplates.ts, `buildSiteBlueprint`.
use runique::{
    prelude::serde_json::{Value, json},
    translation::Lang,
};

use super::Template;
use crate::document::normalized;

struct Official {
    /// Its category too.
    key: &'static str,
    theme: &'static str,
    /// Behind the top of the home page.
    gradient: &'static str,
}

const OFFICIAL: [Official; 6] = [
    official("general", "azur", "ocean"),
    official("gaming", "carbone", "night"),
    official("rp", "royaume", "aurora"),
    official("esport", "braise", "sunset"),
    official("etude", "documentation", "forest"),
    official(DEVELOPERS, "carbone", "night"),
];

/// The community of developers has its own pages.
const DEVELOPERS: &str = "dev";

/// The pages of a template with every module on, the wiki and the blog aside.
const PAGES: usize = 8;
const PAGES_FOR_DEVELOPERS: usize = 6;

const fn official(key: &'static str, theme: &'static str, gradient: &'static str) -> Official {
    Official {
        key,
        theme,
        gradient,
    }
}

pub(super) fn all(lang: Lang) -> Vec<Template> {
    let said = Said(lang);
    let templates = OFFICIAL.iter();
    templates
        .map(|template| {
            let key = template.key;
            let intro = said.text(&format!("intro_{key}"));
            let is_for_developers = key == DEVELOPERS;
            let home = if is_for_developers {
                developers_home(&said, template.gradient, &intro)
            } else {
                usual_home(&said, template.gradient, &intro)
            };
            Template {
                id: format!("official:{key}"),
                official: true,
                name: key.to_string(),
                description: Some(intro),
                category: key.to_string(),
                lang: lang.code().to_string(),
                theme: template.theme.to_string(),
                theme_settings: json!({}),
                home: Some(normalized(&json!({ "type": "doc", "content": home }))),
                page_count: if is_for_developers {
                    PAGES_FOR_DEVELOPERS
                } else {
                    PAGES
                },
                uses: 0,
                mine: false,
                created_at: None,
            }
        })
        .collect()
}

/// The texts of the templates, in the language of the server.
struct Said(Lang);

impl Said {
    fn text(&self, key: &str) -> String {
        self.0.get(&format!("api.site_template_{key}")).into_owned()
    }
}

fn usual_home(said: &Said, gradient: &str, intro: &str) -> Vec<Value> {
    let join = said.text("join");
    let top = vec![
        centered_title(1, &said.text("welcome")),
        centered_words(intro),
        module("join", json!({ "label": join })),
    ];
    let live = json!({ "layout": "2-1", "animation": "slide-up" });
    let news = vec![
        title(2, &said.text("news")),
        module("news", json!({ "limit": 3 })),
    ];
    let articles = vec![
        title(2, &said.text("latest_articles")),
        module("blogList", json!({ "limit": 3 })),
    ];
    vec![
        section(top_look(gradient), vec![top]),
        section(
            live,
            vec![
                vec![module("serverStats", json!({}))],
                vec![module("members", json!({}))],
            ],
        ),
        section(json!({}), vec![news]),
        section(
            json!({ "background": "surface", "width": "full" }),
            vec![articles],
        ),
        last_call(&join),
    ]
}

fn developers_home(said: &Said, gradient: &str, intro: &str) -> Vec<Value> {
    let join = said.text("dev_join");
    let see_projects = said.text("dev_see_projects");
    let figures = ["members", "online", "messages30d", "voiceHours30d"]
        .map(|metric| json!({ "metric": metric }));
    // The page of the statistics is named in the language of the server.
    let statistics = if said.0.code() == "fr" {
        "/~/statistiques"
    } else {
        "/~/stats"
    };

    let top = vec![
        centered_title(1, &said.text("dev_title")),
        centered_words(intro),
        button(&see_projects, "/~/forum", "primary"),
        module("join", json!({ "label": join })),
    ];
    let in_numbers = vec![
        title(2, &said.text("dev_numbers")),
        module("keyStats", json!({ "items": figures })),
    ];
    let most_active = vec![
        title(3, &said.text("dev_most_active")),
        module("leaderboard", json!({ "variant": "xp", "limit": 5 })),
        button(&said.text("dev_see_numbers"), statistics, "ghost"),
    ];
    let own_space = vec![
        title(3, &said.text("dev_own_space")),
        words(&said.text("dev_own_space_lead")),
        button(&said.text("dev_see_own_space"), "/~/me", "secondary"),
    ];
    let news = vec![
        title(2, &said.text("dev_news")),
        module("news", json!({ "limit": 5, "layout": "cards" })),
    ];
    let projects = vec![
        title(2, &said.text("dev_projects")),
        words(&said.text("dev_projects_lead")),
        button(&see_projects, "/~/forum", "secondary"),
    ];
    vec![
        section(top_look(gradient), vec![top]),
        section(json!({ "animation": "slide-up" }), vec![in_numbers]),
        section(json!({ "layout": "2-1" }), vec![most_active, own_space]),
        section(
            json!({ "background": "surface", "width": "full" }),
            vec![news],
        ),
        section(json!({}), vec![projects]),
        last_call(&join),
    ]
}

fn top_look(gradient: &str) -> Value {
    json!({
        "background": "gradient",
        "bgGradient": gradient,
        "width": "full",
        "padding": "large",
        "height": "tall",
        "align": "center",
        "animation": "fade",
    })
}

/// The bottom of the page asks once more to join.
fn last_call(join: &str) -> Value {
    let look = json!({
        "background": "accent",
        "width": "full",
        "align": "center",
        "anchor": "rejoindre",
    });
    let invitation = vec![
        centered_title(2, join),
        module("join", json!({ "label": join })),
    ];
    section(look, vec![invitation])
}

/// One column for each list of blocks. What `look` leaves out takes its usual value.
fn section(look: Value, columns: Vec<Vec<Value>>) -> Value {
    let columns = columns.into_iter();
    let columns: Vec<Value> = columns
        .map(|blocks| json!({ "type": "column", "content": blocks }))
        .collect();
    json!({ "type": "section", "attrs": look, "content": columns })
}

fn module(key: &str, config: Value) -> Value {
    json!({ "type": "module", "attrs": { "module": key, "config": config } })
}

fn button(label: &str, href: &str, variant: &str) -> Value {
    json!({
        "type": "button",
        "attrs": { "label": label, "href": href, "variant": variant, "align": "center" },
    })
}

fn title(level: u8, text: &str) -> Value {
    json!({
        "type": "heading",
        "attrs": { "level": level },
        "content": [{ "type": "text", "text": text }],
    })
}

fn centered_title(level: u8, text: &str) -> Value {
    let mut title = title(level, text);
    title["attrs"]["textAlign"] = "center".into();
    title
}

fn words(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn centered_words(text: &str) -> Value {
    let mut words = words(text);
    words["attrs"] = json!({ "textAlign": "center" });
    words
}
