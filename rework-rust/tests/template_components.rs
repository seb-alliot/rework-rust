use std::{fs, path::Path, sync::Arc};

use runique::{
    config::static_files::StaticConfig,
    templates::{
        constants::{ERROR_CORPS, SIMPLE_TEMPLATES},
        filters::assets::register_asset_filters,
        preprocess::preprocess,
    },
    tera::{Context, Tera},
};
use serde::Serialize;

fn collect_templates(directory: &Path, templates: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(directory).expect("component template directory is readable") {
        let entry = entry.expect("component template entry is readable");
        let path = entry.path();
        if path.is_dir() {
            collect_templates(&path, templates);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "html")
        {
            let name = path
                .strip_prefix("templates")
                .expect("component template is under templates")
                .to_string_lossy()
                .replace('\\', "/");
            let source = fs::read_to_string(path).expect("component template is readable");
            // `{% csrf %}` and the like are Runique's, rewritten before Tera reads them.
            templates.push((name, preprocess(&source)));
        }
    }
}

/// Runique's own templates, which ours include (`csrf.html`).
fn runique_templates() -> Vec<(String, String)> {
    SIMPLE_TEMPLATES
        .iter()
        .chain(ERROR_CORPS)
        .map(|(name, source)| (name.to_string(), preprocess(source)))
        .collect()
}

/// Tera with the filters Runique gives the templates.
fn runique_tera() -> Tera {
    let mut tera = Tera::default();
    register_asset_filters(&mut tera, &StaticConfig::default(), Arc::default());
    tera
}

/// The HTML of a component, its attributes on one line however they are laid out.
fn rendered(tera: &Tera, component: &str, context: &Context, expected: &str) -> String {
    let html = tera
        .render_component(component, context, None, true)
        .expect(expected);
    html.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Serialize)]
struct OptionItem {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
struct Crumb {
    label: &'static str,
    href: &'static str,
}

#[derive(Serialize)]
struct BarItem {
    label: &'static str,
    value_label: &'static str,
    percent: u8,
}

#[derive(Serialize)]
struct ShareSegment {
    label: &'static str,
    value: u32,
    percent: u8,
    percent_label: &'static str,
    count_label: &'static str,
    color: &'static str,
}

#[derive(Serialize)]
struct RuleChip {
    label: &'static str,
    icon: &'static str,
}

#[derive(Serialize)]
struct TagMetrics {
    holders_label: &'static str,
    holders_value: &'static str,
    gained_label: &'static str,
    gained_value: &'static str,
    unknown_label: &'static str,
    unknown_value: &'static str,
    unknown_hint: &'static str,
    days_text: &'static str,
}

#[derive(Serialize)]
struct WrappedCard {
    big: &'static str,
    title: &'static str,
    sub: &'static str,
    rotation: i8,
}

#[derive(Serialize)]
struct PositionedLabel {
    position: u8,
    text: &'static str,
}

#[derive(Serialize)]
struct FunnelStep {
    label: &'static str,
    count_label: &'static str,
    rate_label: &'static str,
    width: u8,
    color: &'static str,
    hint: &'static str,
}

#[derive(Serialize)]
struct IdentityPicture {
    src: &'static str,
    alt: &'static str,
    href: &'static str,
}

#[derive(Serialize)]
struct IdentityFact {
    label: &'static str,
    value: &'static str,
    image_url: &'static str,
    href: &'static str,
}

#[derive(Serialize)]
struct MatchSlot {
    seed: &'static str,
    label: &'static str,
    avatar_url: &'static str,
    score: &'static str,
    winner: bool,
    lost: bool,
    highlight: bool,
}

#[derive(Serialize)]
struct ThumbPalette {
    background: &'static str,
    text: &'static str,
    surface: &'static str,
    surface_strong: &'static str,
    border: &'static str,
    muted: &'static str,
}

#[derive(Serialize)]
struct ThumbColumn {
    weight: u8,
    parts: &'static [&'static str],
}

#[derive(Serialize)]
struct ThumbSection {
    background: &'static str,
    gradient: &'static str,
    tall: bool,
    centered: bool,
    columns: Vec<ThumbColumn>,
}

#[test]
fn nested_component_templates_parse_and_render() {
    let mut templates = runique_templates();
    collect_templates(Path::new("templates/components"), &mut templates);
    assert!(!templates.is_empty());

    let mut tera = runique_tera();
    tera.add_raw_templates(templates)
        .expect("all nested component templates parse and resolve their component calls");
    assert!(tera.contains_component("user"));
    assert!(tera.contains_component("multi_select"));
    assert!(tera.contains_component("searchable_select"));
    assert!(tera.contains_component("breadcrumbs"));
    assert!(tera.contains_component("metric_card"));
    assert!(tera.contains_component("simple_mode_notice"));
    assert!(tera.contains_component("privacy_notice"));
    assert!(tera.contains_component("discord_events_notice"));
    assert!(tera.contains_component("inline_feedback"));
    assert!(tera.contains_component("kpi_tile"));
    assert!(tera.contains_component("birthday_section_header"));
    assert!(tera.contains_component("grade_chip"));
    assert!(tera.contains_component("bar_list"));
    assert!(tera.contains_component("share_bar"));
    assert!(tera.contains_component("sparkline"));
    assert!(tera.contains_component("analytics_skeleton"));
    assert!(tera.contains_component("tournament_champion"));
    assert!(tera.contains_component("tournament_entrant_label"));
    assert!(tera.contains_component("selected_rule_chips"));
    assert!(tera.contains_component("admin_badge"));
    assert!(tera.contains_component("server_tag"));
    assert!(tera.contains_component("identity_card"));
    assert!(tera.contains_component("tournament_match_card"));
    assert!(tera.contains_component("warn_meter"));
    assert!(tera.contains_component("login_dashboard_sketch"));
    assert!(tera.contains_component("site_template_thumb"));
    assert!(tera.contains_component("wrapped_sticker"));
    assert!(tera.contains_component("giveaway_preview"));
    assert!(tera.contains_component("admin_card"));
    assert!(tera.contains_component("admin_stat"));
    assert!(tera.contains_component("admin_content_mix"));
    assert!(tera.contains_component("admin_dashboard_sketch"));
    assert!(tera.contains_component("admin_heatmap"));
    assert!(tera.contains_component("aegis_scale"));
    assert!(tera.contains_component("trend_chart"));
    assert!(tera.contains_component("site_funnel_card"));
    assert!(tera.contains_component("tournament_mini_graph"));
    assert!(tera.contains_component("discord_message_preview"));
    assert!(tera.contains_component("wrapped_global_slide"));
    assert!(tera.contains_component("wrapped_logo"));
    assert!(tera.contains_component("kotbo_mark"));
    assert!(tera.contains_component("tag_joins_card"));

    let mut context = Context::new();
    context.insert("id", "roles");
    context.insert("name", "roles");
    context.insert("values", &["staff"]);
    context.insert(
        "options",
        &[
            OptionItem {
                id: "staff",
                name: "Staff",
            },
            OptionItem {
                id: "member",
                name: "Member",
            },
        ],
    );
    let html = rendered(&tera, "multi_select", &context, "multi-select renders");
    assert!(html.contains("value=\"staff\" selected"));
    assert!(html.contains("value=\"member\""));

    let mut context = Context::new();
    context.insert("label", "You are here");
    context.insert(
        "items",
        &[
            Crumb {
                label: "Home",
                href: "/",
            },
            Crumb {
                label: "Servers",
                href: "/servers",
            },
            Crumb {
                label: "Kotbo",
                href: "",
            },
        ],
    );
    let html = rendered(&tera, "breadcrumbs", &context, "breadcrumbs render");
    assert!(html.contains("href=\"/servers\">Servers</a>"));
    assert!(html.contains("<span aria-current=\"page\">Kotbo</span>"));

    let mut context = Context::new();
    context.insert("label", "Members");
    context.insert("value", "248");
    context.insert("icon", "users");
    context.insert("note", "Last 30 days");
    let html = rendered(&tera, "metric_card", &context, "metric card renders");
    assert!(html.contains("Last 30 days"));
    assert!(html.contains(">248</span>"));

    let mut context = Context::new();
    context.insert("message", "The saved value is between preset steps.");
    let html = rendered(
        &tera,
        "simple_mode_notice",
        &context,
        "simple-mode notice renders",
    );
    assert!(html.contains("role=\"status\""));
    assert!(html.contains("between preset steps"));

    let mut context = Context::new();
    context.insert("text", "Your data is protected.");
    context.insert("terms_label", "Terms");
    context.insert("cookies_label", "Cookies");
    context.insert("show_dpa", &true);
    context.insert("dpa_label", "Data processing agreement");
    let html = rendered(&tera, "privacy_notice", &context, "privacy notice renders");
    assert!(html.contains("/dpa"));
    assert!(html.contains("Data processing agreement"));

    let mut context = Context::new();
    context.insert("can_create_events", &false);
    context.insert("title", "Events unavailable");
    context.insert("description", "The bot cannot create events.");
    let html = rendered(
        &tera,
        "discord_events_notice",
        &context,
        "Discord event notice renders",
    );
    assert!(html.contains("Events unavailable"));
    context.insert("can_create_events", &true);
    let html = rendered(
        &tera,
        "discord_events_notice",
        &context,
        "hidden Discord event notice renders",
    );
    assert!(html.trim().is_empty());
    let mut context = Context::new();
    context.insert("title", "Events unavailable");
    context.insert("description", "The bot cannot create events.");
    let html = rendered(
        &tera,
        "discord_events_notice",
        &context,
        "unknown Discord event capability stays hidden",
    );
    assert!(html.trim().is_empty());

    let mut context = Context::new();
    context.insert("message", "Saved");
    let html = rendered(
        &tera,
        "inline_feedback",
        &context,
        "success feedback renders",
    );
    assert!(html.contains("inline-feedback--success"));
    assert!(html.contains("Saved"));
    context.insert("message", "");
    context.insert("error", "Could not save");
    let html = rendered(&tera, "inline_feedback", &context, "error feedback renders");
    assert!(html.contains("role=\"alert\""));
    assert!(html.contains("Could not save"));

    let mut context = Context::new();
    context.insert("label", "Activity");
    context.insert("value", "18.4%");
    context.insert("compare", &true);
    context.insert("direction", "up");
    context.insert("verdict", "up");
    context.insert("delta_label", "+2.1%");
    let html = rendered(&tera, "kpi_tile", &context, "KPI tile renders");
    assert!(html.contains("kpi-tile__delta--up"));
    assert!(html.contains("+2.1%"));

    let mut context = Context::new();
    context.insert("icon", "cake");
    context.insert("title", "Birthdays");
    context.insert("description", "Upcoming member birthdays.");
    let html = rendered(
        &tera,
        "birthday_section_header",
        &context,
        "birthday section header renders",
    );
    assert!(html.contains("Upcoming member birthdays."));

    let mut context = Context::new();
    context.insert("name", "Moderation");
    context.insert("color", "#8b5cf6");
    context.insert("small", &true);
    let html = rendered(&tera, "grade_chip", &context, "staff grade chip renders");
    assert!(html.contains("grade-chip--small"));
    assert!(html.contains("Moderation"));

    let mut context = Context::new();
    context.insert(
        "items",
        &[
            BarItem {
                label: "Messages",
                value_label: "120",
                percent: 75,
            },
            BarItem {
                label: "Reactions",
                value_label: "40",
                percent: 25,
            },
        ],
    );
    let html = rendered(&tera, "bar_list", &context, "analytics bar list renders");
    assert!(html.contains("width: 75%;"));
    assert!(html.contains("Messages"));

    let mut context = Context::new();
    context.insert("label", "Active members");
    context.insert("value", "248");
    context.insert("hint", "Last 30 days");
    context.insert("icon", "users");
    context.insert("tone", "success");
    context.insert("delta_label", "+4.2%");
    context.insert("delta_tone", "up");
    context.insert("delta_icon", "arrow-up");
    context.insert("sparkline_id", "test-stat");
    context.insert("sparkline_points", "0,18 18,13 36,15 54,7 72,3");
    context.insert(
        "sparkline_area",
        "M0,22 L0,18 L18,13 L36,15 L54,7 L72,3 L72,22 Z",
    );
    let html = rendered(
        &tera,
        "admin_stat",
        &context,
        "admin stat renders prepared state",
    );
    assert!(html.contains("admin-stat__delta--up"));
    assert!(html.contains("Last 30 days"));
    assert!(html.contains("points=\"0,18 18,13 36,15 54,7 72,3\""));

    let mut context = Context::new();
    context.insert("tag", "Community");
    context.insert("badge_url", "/badge.svg");
    context.insert("title", "Server community tag");
    context.insert("href", "/server");
    let html = rendered(&tera, "server_tag", &context, "server tag renders");
    assert!(html.contains("href=\"/server\""));
    assert!(html.contains("src=\"/badge.svg\""));
    assert!(html.contains(">Community</span>"));

    let mut context = Context::new();
    context.insert("title", "Kotbo Community");
    context.insert("subtitle", "Demo server");
    context.insert("banner_url", "/banner.svg");
    context.insert("square", &true);
    context.insert(
        "pictures",
        &[
            IdentityPicture {
                src: "/avatar.svg",
                alt: "Kotbo",
                href: "",
            },
            IdentityPicture {
                src: "/member.svg",
                alt: "Member",
                href: "/members",
            },
        ],
    );
    context.insert(
        "facts",
        &[
            IdentityFact {
                label: "Members",
                value: "248",
                image_url: "",
                href: "/members",
            },
            IdentityFact {
                label: "Language",
                value: "French",
                image_url: "",
                href: "",
            },
        ],
    );
    let html = rendered(
        &tera,
        "identity_card",
        &context,
        "identity card renders pictures and facts",
    );
    assert!(html.contains("identity-card__pictures--lifted"));
    assert!(html.contains("href=\"/members\""));
    assert!(html.contains("Kotbo Community"));

    let mut context = Context::new();
    context.insert("title_html", "<h3>Community giveaway</h3>");
    context.insert("description_html", "Win a <strong>VIP</strong> role!");
    context.insert("footer_html", "Ends in 2 days");
    context.insert("accent_color", "#5865f2");
    context.insert("button_label", "Join");
    context.insert("button_style", "success");
    let html = rendered(
        &tera,
        "giveaway_preview",
        &context,
        "static giveaway preview renders prepared content",
    );
    assert!(html.contains("giveaway-preview__button--success"));
    assert!(html.contains("Win a <strong>VIP</strong> role!"));
    assert!(html.contains("Ends in 2 days"));

    let mut context = Context::new();
    context.insert("number", "12");
    context.insert("aria_label", "Match 12");
    context.insert("status", "done");
    context.insert("schedule", "Saturday, 18:00");
    context.insert(
        "slots",
        &[
            MatchSlot {
                seed: "1",
                label: "Camille",
                avatar_url: "/avatar.svg",
                score: "2",
                winner: true,
                lost: false,
                highlight: false,
            },
            MatchSlot {
                seed: "4",
                label: "Noor",
                avatar_url: "",
                score: "1",
                winner: false,
                lost: true,
                highlight: false,
            },
        ],
    );
    let html = rendered(
        &tera,
        "tournament_match_card",
        &context,
        "static tournament match renders",
    );
    assert!(html.contains("tournament-match-card__name--winner"));
    assert!(html.contains("Camille"));
    assert!(html.contains("Saturday, 18:00"));

    let mut context = Context::new();
    context.insert("count_label", "2/4");
    context.insert("title", "Two warnings, two before demotion");
    context.insert("tone", "warning");
    context.insert("steps", &[true, true, false, false]);
    let html = rendered(
        &tera,
        "warn_meter",
        &context,
        "warning meter renders prepared segments",
    );
    assert_eq!(html.matches("warn-meter__step--active").count(), 2);

    let mut context = Context::new();
    context.insert("id", "login-sketch-test");
    context.insert("label_servers", "Servers");
    context.insert("label_analytics", "Analytics");
    context.insert("label_logs", "Logs");
    let html = rendered(
        &tera,
        "login_dashboard_sketch",
        &context,
        "login dashboard sketch renders",
    );
    assert!(html.contains("url(#sketch-pencil-login-sketch-test)"));
    assert!(html.contains(">Analytics</text>"));

    let mut context = Context::new();
    context.insert("accent", "#6366f1");
    context.insert("radius", &8);
    context.insert(
        "palette",
        &ThumbPalette {
            background: "#111827",
            text: "#f9fafb",
            surface: "#1f2937",
            surface_strong: "#374151",
            border: "#4b5563",
            muted: "#9ca3af",
        },
    );
    context.insert(
        "sections",
        &[ThumbSection {
            background: "gradient",
            gradient: "ocean",
            tall: true,
            centered: true,
            columns: vec![
                ThumbColumn {
                    weight: 1,
                    parts: &["title", "text", "button"],
                },
                ThumbColumn {
                    weight: 2,
                    parts: &["media", "cards"],
                },
            ],
        }],
    );
    let html = rendered(
        &tera,
        "site_template_thumb",
        &context,
        "site template thumbnail renders prepared theme and layout",
    );
    assert!(html.contains("site-template-thumb__gradient--ocean"));
    assert!(html.contains("site-template-thumb__part--button"));
    assert!(html.contains("--site-radius: 8px"));

    let mut context = Context::new();
    context.insert("size", &92);
    context.insert("logo_size", &57);
    context.insert("polygon_points", "50% 3.5%, 68% 7%, 83% 18%, 96.5% 50%");
    context.insert("number_path", "M 28 20 H 80 V 72");
    context.insert("word_path", "M 18 115 H 30");
    context.insert("id", "sticker-test");
    let html = rendered(
        &tera,
        "wrapped_sticker",
        &context,
        "wrapped sticker renders prepared outline and logo",
    );
    assert!(html.contains("clip-path: polygon(50% 3.5%"));
    assert!(html.contains("id=\"sticker-test\""));

    let mut context = Context::new();
    context.insert("total_value", &100);
    context.insert("show_counts", &true);
    context.insert(
        "segments",
        &[
            ShareSegment {
                label: "Members",
                value: 72,
                percent: 72,
                percent_label: "72%",
                count_label: "72",
                color: "#818cf8",
            },
            ShareSegment {
                label: "Bots",
                value: 28,
                percent: 28,
                percent_label: "28%",
                count_label: "28",
                color: "#34d399",
            },
        ],
    );
    let html = rendered(&tera, "share_bar", &context, "share bar renders");
    assert!(html.contains("width: 72%;"));
    assert!(html.contains("72%"));
    assert!(html.contains(">28</span>"));

    let mut context = Context::new();
    context.insert("id", "sparkline-test");
    context.insert("points", "1.5,20 18,13 35,16");
    context.insert("area", "M1.5,22 L1.5,20 L18,13 L35,16 Z");
    let html = rendered(&tera, "sparkline", &context, "sparkline renders");
    assert!(html.contains("points=\"1.5,20 18,13 35,16\""));
    assert!(html.contains("spark-gradient-sparkline-test"));

    let mut context = Context::new();
    context.insert("compact", &true);
    context.insert("compact_rows", &[1, 2, 3]);
    let html = rendered(
        &tera,
        "analytics_skeleton",
        &context,
        "compact analytics skeleton renders",
    );
    assert!(html.contains("aria-busy=\"true\""));
    assert_eq!(html.matches("analytics-skeleton__compact-row").count(), 3);
    let html = rendered(
        &tera,
        "analytics_skeleton",
        &Context::new(),
        "full analytics skeleton renders",
    );
    assert_eq!(html.matches("analytics-skeleton__card").count(), 5);
    assert!(html.contains("analytics-skeleton__chart-area"));

    let mut context = Context::new();
    context.insert("name", "Camille wins the tournament");
    context.insert("avatar_url", "/avatar.png");
    let html = rendered(
        &tera,
        "tournament_champion",
        &context,
        "tournament champion renders",
    );
    assert!(html.contains("Camille wins the tournament"));
    assert!(html.contains("src=\"/avatar.png\""));

    let mut context = Context::new();
    context.insert("label", "Noor");
    context.insert("initial", "N");
    context.insert("withdrawn", &true);
    context.insert("withdrawn_label", "Withdrawn");
    let html = rendered(
        &tera,
        "tournament_entrant_label",
        &context,
        "tournament entrant renders",
    );
    assert!(html.contains("tournament-entrant__name--withdrawn"));
    assert!(html.contains("(Withdrawn)"));

    let mut context = Context::new();
    context.insert(
        "rules",
        &[
            RuleChip {
                label: "Spam",
                icon: "message-square-warning",
            },
            RuleChip {
                label: "Blocked links",
                icon: "link",
            },
        ],
    );
    let html = rendered(
        &tera,
        "selected_rule_chips",
        &context,
        "selected rule chips render",
    );
    assert!(html.contains("Blocked links"));
    assert!(html.contains("#message-square-warning"));

    let mut context = Context::new();
    context.insert("label", "Online");
    context.insert("tone", "success");
    context.insert("dot", &true);
    context.insert("pulse", &true);
    let html = rendered(&tera, "admin_badge", &context, "admin badge renders");
    assert!(html.contains("admin-badge__dot--pulse"));
    assert!(html.contains("Online"));

    let mut context = Context::new();
    context.insert("size", &48);
    context.insert("halo", &true);
    let html = rendered(&tera, "kotbo_mark", &context, "Kotbo mark renders");
    assert!(html.contains("--mark-size: 48px"));
    assert!(html.contains("kotbo-mark__halo"));

    let mut context = Context::new();
    context.insert("title", "Tag impact");
    context.insert("description", "Estimated joins.");
    context.insert("empty_text", "No data.");
    context.insert(
        "tag",
        &TagMetrics {
            holders_label: "Tag holders",
            holders_value: "36",
            gained_label: "New",
            gained_value: "+12",
            unknown_label: "Unknown source",
            unknown_value: "8",
            unknown_hint: "8 joins are not attributed.",
            days_text: "Measured over 30 days",
        },
    );
    let html = rendered(&tera, "tag_joins_card", &context, "tag joins card renders");
    assert!(html.contains("8 joins are not attributed."));
    assert!(html.contains("Measured over 30 days"));
}

#[test]
fn newly_added_presentational_components_render_prepared_data() {
    let mut templates = runique_templates();
    collect_templates(Path::new("templates/components"), &mut templates);
    let mut tera = runique_tera();
    tera.add_raw_templates(templates)
        .expect("all component templates parse");

    let mut context = Context::new();
    context.insert("kind", "totals");
    context.insert("lead", "Your year in Kotbo");
    context.insert(
        "cards",
        &[WrappedCard {
            big: "120",
            title: "Messages",
            sub: "",
            rotation: 0,
        }],
    );
    let html = rendered(
        &tera,
        "wrapped_global_slide",
        &context,
        "wrapped global slide renders",
    );
    assert!(html.contains("Your year in Kotbo"));
    assert!(html.contains("Messages"));

    let mut context = Context::new();
    context.insert("channel", "welcome");
    context.insert("sanitized_content_html", "<p>Welcome!</p>");
    let html = rendered(
        &tera,
        "discord_message_preview",
        &context,
        "Discord preview renders prepared message HTML",
    );
    assert!(html.contains("<p>Welcome!</p>"));
    assert!(html.contains("discord-message-preview__bot"));

    let mut context = Context::new();
    context.insert("review_width", &55);
    context.insert("auto_width", &80);
    context.insert("marker", &67);
    context.insert("aria_label", "Moderation scale");
    context.insert(
        "labels",
        &[PositionedLabel {
            position: 55,
            text: "55",
        }],
    );
    context.insert("zone_labels", &["None", "Review", "Automatic action"]);
    let html = rendered(&tera, "aegis_scale", &context, "moderation scale renders");
    assert!(html.contains("width: 25%;"));
    assert!(html.contains("left: 67%;"));

    let mut context = Context::new();
    context.insert("number_path", "M 10 10 L 80 80");
    context.insert("word_path", "M 18 115 H 30");
    context.insert("id", "wrapped-test");
    context.insert("size", &64);
    let html = rendered(
        &tera,
        "wrapped_logo",
        &context,
        "wrapped logo renders fixed path data",
    );
    assert!(html.contains("width=\"81."));
    assert!(html.contains("url(#wrapped-test)"));

    let mut context = Context::new();
    context.insert("title", "Site funnel");
    context.insert("description", "Visitor conversions");
    context.insert(
        "steps",
        &[FunnelStep {
            label: "Visitors",
            count_label: "120",
            rate_label: "",
            width: 100,
            color: "#818cf8",
            hint: "",
        }],
    );
    let html = rendered(&tera, "site_funnel_card", &context, "site funnel renders");
    assert!(html.contains("Visitors"));
    assert!(html.contains("width: 100%;"));
}
