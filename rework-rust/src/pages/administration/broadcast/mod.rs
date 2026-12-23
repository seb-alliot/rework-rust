//! `/admin/broadcast`: the announcements sent to every server, as
//! `admin/Broadcast.svelte`. Its five views come with the page, so that a draft
//! outlives a look at the others; `?open=` shows the report of one beside the
//! history.
mod answers;
mod channels;
mod history;
mod library;

use std::collections::BTreeMap;

use runique::prelude::*;

use super::{console::Console, visit::Visit};
use crate::{
    administration::broadcast::{media, read_emojis, templates as saved_templates},
    pages::dashboard::shared::{
        page_links::query_of,
        route_answers::{query_in, read_answer, read_long_answer_or_say},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};
use answers::{BotEmoji, Draft, Emojis, Log, Logs, Media, SavedTemplate, SavedTemplates, Servers};
use channels::{Channels, Choice};
use history::{History, Report};
use library::{Emoji, Library, Templates};

const TEMPLATE: &str = "pages/administration/broadcast.html";
const PATH: &str = "/admin/broadcast";
const HISTORY: &str = "/api/admin/broadcast?limit=50";
const CHANNELS: &str = "/api/admin/broadcast/channels";

const COMPOSE: &str = "compose";
const VIEWS: [(&str, &str); 5] = [
    (COMPOSE, "cns_bc_tab_compose"),
    ("media", "anx_exp_images"),
    ("templates", "giv_tab_templates"),
    ("channels", "cns_channels_title"),
    ("history", "ste_history"),
];

const TEXTS: &[&str] = &[
    "adm_announce_failed",
    "announcements_broadcast_channel",
    "at_trigger_media",
    "ba_remove",
    "cns_actions",
    "cns_aud_date",
    "cns_aud_on_broadcast",
    "cns_bc_ask_card",
    "cns_bc_ask_desc",
    "cns_bc_bar_title",
    "cns_bc_bold",
    "cns_bc_broadcast",
    "cns_bc_cancel",
    "cns_bc_cancelled",
    "cns_bc_centre",
    "cns_bc_closes_at",
    "cns_bc_code",
    "cns_bc_codeblock",
    "cns_bc_col_reach",
    "cns_bc_color",
    "cns_bc_color_hex",
    "cns_bc_dry",
    "cns_bc_dry_about",
    "cns_bc_dry_ok",
    "cns_bc_dry_title",
    "cns_bc_drying",
    "cns_bc_emo_body",
    "cns_bc_emo_none",
    "cns_bc_emo_search_ph",
    "cns_bc_emo_title",
    "cns_bc_emoji_pick",
    "cns_bc_emojis",
    "cns_bc_emojis_title",
    "cns_bc_en_card",
    "cns_bc_en_channel",
    "cns_bc_en_desc",
    "cns_bc_en_save",
    "cns_bc_en_server",
    "cns_bc_english",
    "cns_bc_entry_ask",
    "cns_bc_entry_deleted",
    "cns_bc_everyone",
    "cns_bc_failures",
    "cns_bc_feedback_add",
    "cns_bc_feedback_label",
    "cns_bc_follow_all",
    "cns_bc_following",
    "cns_bc_footer_en",
    "cns_bc_fr_card",
    "cns_bc_fr_channel",
    "cns_bc_fr_desc",
    "cns_bc_fr_save",
    "cns_bc_fr_server",
    "cns_bc_here",
    "cns_bc_image",
    "cns_bc_image_deleted",
    "cns_bc_img_bad",
    "cns_bc_img_check",
    "cns_bc_img_drop",
    "cns_bc_img_drop_or",
    "cns_bc_img_link_bad",
    "cns_bc_img_lost",
    "cns_bc_img_lost_about",
    "cns_bc_img_ok",
    "cns_bc_img_ph",
    "cns_bc_img_remove",
    "cns_bc_img_upload",
    "cns_bc_in_1h",
    "cns_bc_in_3h",
    "cns_bc_italic",
    "cns_bc_kept_about",
    "cns_bc_kept_load",
    "cns_bc_kept_none",
    "cns_bc_kept_none_about",
    "cns_bc_kept_title",
    "cns_bc_lib_about",
    "cns_bc_lib_image",
    "cns_bc_lib_none_about",
    "cns_bc_lib_thumbnail",
    "cns_bc_link",
    "cns_bc_media_card",
    "cns_bc_media_desc",
    "cns_bc_media_none",
    "cns_bc_media_none_about",
    "cns_bc_message_en",
    "cns_bc_message_en_ph",
    "cns_bc_message_ph",
    "cns_bc_new_ph",
    "cns_bc_new_title",
    "cns_bc_no_source",
    "cns_bc_no_source_about",
    "cns_bc_no_source_go",
    "cns_bc_none",
    "cns_bc_none_about",
    "cns_bc_ok_go",
    "cns_bc_ok_later",
    "cns_bc_ok_now",
    "cns_bc_ok_plan",
    "cns_bc_ok_route",
    "cns_bc_ok_route_about",
    "cns_bc_ok_send",
    "cns_bc_ok_title",
    "cns_bc_pick_channel",
    "cns_bc_pick_server",
    "cns_bc_plan_about",
    "cns_bc_plan_card",
    "cns_bc_plan_date",
    "cns_bc_plan_invalid",
    "cns_bc_plan_later",
    "cns_bc_poll_add",
    "cns_bc_poll_choices",
    "cns_bc_poll_more",
    "cns_bc_poll_remove",
    "cns_bc_pre_content",
    "cns_bc_pre_mode",
    "cns_bc_pre_source",
    "cns_bc_preflight",
    "cns_bc_preview_empty",
    "cns_bc_quote",
    "cns_bc_rep_feedback",
    "cns_bc_rep_feedback_none",
    "cns_bc_rep_none",
    "cns_bc_rep_poll",
    "cns_bc_rep_skipped",
    "cns_bc_report",
    "cns_bc_reset_title",
    "cns_bc_reuse",
    "cns_bc_send_all",
    "cns_bc_send_plan",
    "cns_bc_shortcuts",
    "cns_bc_spoiler",
    "cns_bc_srv_channel",
    "cns_bc_srv_follow",
    "cns_bc_srv_none",
    "cns_bc_state_incomplete",
    "cns_bc_state_planned",
    "cns_bc_state_ready",
    "cns_bc_strike",
    "cns_bc_sum_help",
    "cns_bc_template_deleted",
    "cns_bc_templates_title",
    "cns_bc_title_emoji",
    "cns_bc_title_en",
    "cns_bc_title_hint",
    "cns_bc_title_ph",
    "cns_bc_tomorrow",
    "cns_bc_tonight",
    "cns_bc_tpl_card",
    "cns_bc_tpl_desc",
    "cns_bc_tpl_load",
    "cns_bc_tpl_none_about",
    "cns_bc_underline",
    "cns_bc_views",
    "cns_bc_visuals",
    "cns_bc_visuals_desc",
    "cns_bc_write_card",
    "cns_bil_none",
    "cns_col_server",
    "cns_fb_status",
    "cns_refresh",
    "cns_servers_none",
    "common_cancel",
    "common_close",
    "common_delete",
    "common_reason_fill_field",
    "common_reset",
    "common_save",
    "d1_dme_markdown_discord",
    "d1_dme_preview",
    "d1_emoji_search",
    "d1_fb_field_message",
    "d1_fb_sending",
    "e1_tickets_field_title",
    "e1_tickets_status_orphaned",
    "e7_alr_field_target",
    "embed_builder_footer_header",
    "embed_builder_save_template_btn",
    "giv_cfg_thumbnail_label",
    "giv_tpl_confirm_delete_title",
    "giv_tpl_delete_title",
    "giv_tpl_name_label",
    "giv_tpl_none",
    "iv_copy_link",
    "pfm_sending",
    "ste_saving",
    "ste_schedule",
    "tam_tpl_use",
    "wfm_preview",
];

/// What the scripts write or say.
const SAID: &[&str] = &[
    "anx_type_image",
    "anx_type_text",
    "cbx_configured",
    "channel_links_link_copied",
    "cns_bc_already_subscribed",
    "cns_bc_bar_servers",
    "cns_bc_both_images",
    "cns_bc_channel_removed",
    "cns_bc_channel_set",
    "cns_bc_channel_set_not_subscribed",
    "cns_bc_channel_set_subscribed",
    "cns_bc_chars",
    "cns_bc_config_error",
    "cns_bc_content_loaded",
    "cns_bc_copy_failed",
    "cns_bc_date_invalid",
    "cns_bc_date_required",
    "cns_bc_date_unset",
    "cns_bc_draft_reset",
    "cns_bc_dry_run_error",
    "cns_bc_dry_run_result",
    "cns_bc_emo_count",
    "cns_bc_image_attached",
    "cns_bc_image_hosted",
    "cns_bc_image_selected",
    "cns_bc_img_data",
    "cns_bc_img_heavy",
    "cns_bc_img_hosted",
    "cns_bc_img_http",
    "cns_bc_img_outside",
    "cns_bc_img_protocol",
    "cns_bc_img_signed",
    "cns_bc_img_unread",
    "cns_bc_img_url_bad",
    "cns_bc_need_date",
    "cns_bc_need_english",
    "cns_bc_need_label",
    "cns_bc_need_message",
    "cns_bc_need_poll",
    "cns_bc_need_source",
    "cns_bc_no_compatible_channel",
    "cns_bc_not_configured",
    "cns_bc_ok_final",
    "cns_bc_ok_plan",
    "cns_bc_ok_quote",
    "cns_bc_ok_send",
    "cns_bc_over_english",
    "cns_bc_over_footer",
    "cns_bc_over_message",
    "cns_bc_over_title",
    "cns_bc_planned_on",
    "cns_bc_pre_alone",
    "cns_bc_pre_instant",
    "cns_bc_pre_now",
    "cns_bc_pre_source_about",
    "cns_bc_reset_ask",
    "cns_bc_save_error",
    "cns_bc_scheduled",
    "cns_bc_send_error",
    "cns_bc_send_final",
    "cns_bc_send_now",
    "cns_bc_send_planned",
    "cns_bc_sent",
    "cns_bc_source_removed",
    "cns_bc_source_saved",
    "cns_bc_subscribe_all_done",
    "cns_bc_subscribe_failed",
    "cns_bc_subscribe_failed_default",
    "cns_bc_subscribe_skipped",
    "cns_bc_subscribed",
    "cns_bc_sum_counts",
    "cns_bc_sum_impossible",
    "cns_bc_sum_line",
    "cns_bc_sum_missing",
    "cns_bc_sum_title",
    "cns_bc_template_name_required",
    "cns_bc_template_saved",
    "cns_bc_thumbnail_attached",
    "cns_bc_unknown",
    "cns_bc_unsupported_format",
    "cns_bc_untitled",
    "cns_bc_upload_failed",
    "common_reset",
    "d1_dme_sample_text",
    "giv_cfg_thumbnail_label",
    "planning_reminder_at",
    "sm_placeholder_option_n",
    "ste_status_scheduled",
];

/// What an announcement starts with. It is sent as it is, in the language of the
/// channel it goes to, whichever the one of the page.
#[derive(Serialize)]
struct Usual {
    title: &'static str,
    footer: &'static str,
    title_en: &'static str,
    footer_en: &'static str,
    color: &'static str,
    feedback_label: &'static str,
}

const USUAL: Usual = Usual {
    title: "📢 Annonce Globale Kotbo",
    footer: "Système d'annonce globale Kotbo",
    title_en: "📢 Kotbo Global Announcement",
    footer_en: "Kotbo global announcement system",
    color: "#5865F2",
    feedback_label: "Donner mon avis",
};

/// What Discord takes in the card of a message, and the bot in a poll.
#[derive(Serialize)]
struct Limits {
    title: usize,
    message: usize,
    footer: usize,
    option: usize,
    fewest_options: usize,
    most_options: usize,
    /// Of a picture, in megabytes.
    picture: usize,
}

const LIMITS: Limits = Limits {
    title: 256,
    message: 4000,
    footer: 2048,
    option: 80,
    fewest_options: 2,
    most_options: 5,
    picture: 8,
};

/// The colours of the picker; those with a text of ours are translated.
const COLOURS: [(&str, &str); 7] = [
    ("#5865F2", "Discord"),
    ("#57F287", "us_sound_type_success"),
    ("#FEE75C", "cns_bc_color_warning"),
    ("#ED4245", "aegis_did_ALERT"),
    ("#EB459E", "Kotbo"),
    ("#00B0F4", "us_sound_type_info"),
    ("#2B2D31", "nav_theme_dark_short"),
];
const BRANDS: [&str; 2] = ["Discord", "Kotbo"];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    tab: String,
    open: String,
}

/// What `pages/administration/broadcast.html` shows.
#[derive(Serialize)]
struct BroadcastPage {
    view: &'static str,
    views: Vec<View>,
    known: Known,
    usual: Usual,
    limits: Limits,
    /// `PNG, JPEG, GIF, WEBP - 8 Mo max`
    picture_kinds: String,
    colours: Vec<Colour>,
    library: Library,
    templates: Templates,
    emojis: Vec<Emoji>,
    channels: Channels,
    history: History,
    report: Option<Report>,
    said: Texts,
    text: Texts,
}

/// `components/actions/filters.html`.
#[derive(Serialize)]
struct View {
    label: String,
    href: String,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<String>,
}

#[derive(Serialize)]
struct Colour {
    hex: &'static str,
    name: String,
}

/// What the draft depends on, read again by the scripts with the live parts.
#[derive(Serialize)]
struct Known {
    has_source: bool,
    servers: usize,
    /// Why the source isn't known.
    failure: Option<String>,
    /// The announcement channels of each server.
    followable: BTreeMap<String, Vec<Choice>>,
    /// What the editor may take back, by the id of its announcement or template.
    drafts: BTreeMap<String, Draft>,
}

pub async fn broadcast(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let pictures = async {
        let latest = query_in("/media?limit=60")?;
        media::read(visit.engine(), visit.admin(), latest).await
    };
    let saved = saved_templates::read(visit.engine(), visit.admin());
    let (logs, servers, pictures, saved, emojis) = tokio::join!(
        visit.ask_bot_or_say::<Logs>(HISTORY),
        visit.ask_bot_or_say::<Servers>(CHANNELS),
        read_long_answer_or_say::<Media>(pictures),
        read_long_answer_or_say::<SavedTemplates>(saved),
        read_answer::<Emojis>(read_emojis(visit.admin())),
    );
    let answers = Answers {
        logs: logs.map(|read| read.logs),
        servers,
        pictures,
        saved: saved.map(|read| read.templates),
        emojis: emojis.unwrap_or_default().emojis,
    };
    let listed = answers.logs.as_deref().unwrap_or_default();
    // One deleted since is simply closed.
    let report = match listed.iter().find(|log| log.id == asked.open) {
        Some(log) => Some(Report::read(&visit, log).await),
        None => None,
    };
    let page = BroadcastPage::of(answers, report, &asked.tab);
    let console = Console::of(&visit.session, PATH).described(text("cns_bc_desc"));
    visit.show(TEMPLATE, &console, "broadcast", &page).await
}

/// What was read; the error is what to say instead.
struct Answers {
    logs: Result<Vec<Log>, String>,
    servers: Result<Servers, String>,
    pictures: Result<Media, String>,
    saved: Result<Vec<SavedTemplate>, String>,
    emojis: Vec<BotEmoji>,
}

impl Known {
    fn of(
        servers: &Servers,
        failure: Option<String>,
        logs: &[Log],
        saved: &[SavedTemplate],
    ) -> Self {
        let sent = logs.iter().map(|log| (log.id.clone(), log.draft.clone()));
        let kept = saved
            .iter()
            .map(|template| (template.id.clone(), template.draft.clone()));
        Self {
            has_source: servers.source_channel.is_some(),
            servers: servers.guilds.len(),
            failure,
            followable: channels::followable(&servers.guilds),
            drafts: sent.chain(kept).collect(),
        }
    }
}

impl BroadcastPage {
    fn of(answers: Answers, report: Option<Report>, asked: &str) -> Self {
        let (servers, unread) = match answers.servers {
            Ok(read) => (read, None),
            Err(why) => (Servers::default(), Some(why)),
        };
        let logs = answers.logs.as_deref().unwrap_or_default();
        let saved = answers.saved.as_deref().unwrap_or_default();
        let known = Known::of(&servers, unread.clone(), logs, saved);
        let library = Library::of(answers.pictures);
        let templates = Templates::of(&answers.saved);
        let channels = Channels::of(&servers, unread);
        let history = History::of(&answers.logs);

        let view = VIEWS.iter().map(|(id, _)| *id).find(|id| *id == asked);
        let view = view.unwrap_or(COMPOSE);
        let count_of = |id: &str| match id {
            "media" => Some(library.count()),
            "templates" => Some(templates.count()),
            "channels" => Some(channels.to_set_up()),
            "history" => Some(history.scheduled()),
            _ => None,
        };
        let views = VIEWS
            .iter()
            .map(|&(id, label)| View {
                label: text(label),
                href: query_of(&[("tab", id)]),
                active: id == view,
                count: count_of(id).map(|count| number(count as i64)),
            })
            .collect();
        let colours = COLOURS
            .iter()
            .map(|&(hex, name)| Colour {
                hex,
                name: if BRANDS.contains(&name) {
                    name.to_string()
                } else {
                    text(name)
                },
            })
            .collect();
        Self {
            view,
            views,
            known,
            usual: USUAL,
            limits: LIMITS,
            picture_kinds: text_with("cns_bc_img_kinds", &[("n", &LIMITS.picture.to_string())]),
            colours,
            library,
            templates,
            emojis: answers.emojis.into_iter().map(Emoji::of).collect(),
            channels,
            history,
            report,
            said: texts(SAID),
            text: texts(TEXTS),
        }
    }
}
