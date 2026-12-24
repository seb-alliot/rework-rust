//! `/dev/formulaires`: every form of `formulaires/` as its page shows it, once
//! as it opens, once refused, once locked, and as the database refuses it when
//! it can. Nothing is read from the database nor saved: these forms have no
//! address to be sent to. In production, the page doesn't exist.
//!
//! The other forms are drawn whole, folded by theme: `bare_forms`.
mod bare_forms;

use runique::{
    http::request::Request as Page,
    prelude::{FormAccess, IntoResponse, Response, RuniqueForm, Serialize, StatusCode, is_dev},
    translation::{t, tf},
};

use crate::formulaires::{
    administration::{
        AchievementGrant, BrandServer, FeedbackReply, GlobalAdmin, GlobalBan, ServerPlan,
        SubscriptionMove,
    },
    analytics::ChartNote,
    channels_management::{RenamedChannel, RenamedOpenChannel},
    custom_forms::AcceptedCapMode,
    doing_lists::{CardComment, NewCard},
    economy::{GuildDissolution, Reset},
    linked_channels::MemberSettings,
    members::{LinkedAccount, ModeratorNote},
    network::{AttachedServer, NetworkName},
    nicknames::BannedWord,
    recruitment::{ApprovedCandidate, Refusal},
    security::ShieldPanel,
    server_settings::{BotLanguage, TimeZone},
    shared::{refuse_saying, sent_as},
    staff::ImportedRole,
    tickets::{ChannelName, Priority, TicketClosing},
    tutoring::LogbookEntry,
    updates::{Feedback, NewsChannel},
};

const TEMPLATE: &str = "pages/forms_demo.html";

const SERVER: &str = "100000000000000001";
const CHANNEL: &str = "100000000000000002";
const ACCOUNT: &str = "100000000000000003";
const ROLE: &str = "100000000000000004";

const LINK_MODES: [(&str, &str); 3] = [
    ("BOTH", "Dans les deux sens"),
    ("SEND_ONLY", "Envoi seul"),
    ("RECEIVE_ONLY", "Réception seule"),
];
const LINK_WRITINGS: [(&str, &str); 2] = [("WEBHOOK", "Webhook"), ("EMBED", "Encart")];

/// The name of each form in `request.form`: `save` looks for its row under it.
const NAMES: &[(&str, &str)] = &[
    ("AchievementGrant", AchievementGrant::NAME),
    ("BrandServer", BrandServer::NAME),
    ("FeedbackReply", FeedbackReply::NAME),
    ("GlobalAdmin", GlobalAdmin::NAME),
    ("GlobalBan", GlobalBan::NAME),
    ("ServerPlan", ServerPlan::NAME),
    ("SubscriptionMove", SubscriptionMove::NAME),
    ("ChartNote", ChartNote::NAME),
    ("RenamedChannel", RenamedChannel::NAME),
    ("RenamedOpenChannel", RenamedOpenChannel::NAME),
    ("AcceptedCapMode", AcceptedCapMode::NAME),
    ("CardComment", CardComment::NAME),
    ("NewCard", NewCard::NAME),
    ("GuildDissolution", GuildDissolution::NAME),
    ("Reset", Reset::NAME),
    ("MemberSettings", MemberSettings::NAME),
    ("LinkedAccount", LinkedAccount::NAME),
    ("ModeratorNote", ModeratorNote::NAME),
    ("AttachedServer", AttachedServer::NAME),
    ("NetworkName", NetworkName::NAME),
    ("BannedWord", BannedWord::NAME),
    ("ApprovedCandidate", ApprovedCandidate::NAME),
    ("Refusal", Refusal::NAME),
    ("ShieldPanel", ShieldPanel::NAME),
    ("BotLanguage", BotLanguage::NAME),
    ("TimeZone", TimeZone::NAME),
    ("ImportedRole", ImportedRole::NAME),
    ("ChannelName", ChannelName::NAME),
    ("Priority", Priority::NAME),
    ("TicketClosing", TicketClosing::NAME),
    ("LogbookEntry", LogbookEntry::NAME),
    ("Feedback", Feedback::NAME),
    ("NewsChannel", NewsChannel::NAME),
];

#[derive(Serialize)]
struct Shown<F> {
    state: String,
    form: F,
}

/// Four forms, each with its own name, filled by `fill` as their page and their
/// route do.
fn four<F: RuniqueForm>(page: &Page, names: [&'static str; 4], fill: impl Fn(&mut F)) -> [F; 4] {
    names.map(|name| {
        let mut form = page.form::<F>(name);
        fill(&mut form);
        form
    })
}

/// What only the database refuses: the status of the route, the field it is shown
/// under, and its text.
type Stored = (StatusCode, &'static str, String);

/// `sent`: what is refused, by the name the form gives the field. Empty for a
/// form that refuses nothing.
async fn in_every_state<F: RuniqueForm>(
    [opened, mut refused, mut full, mut locked]: [F; 4],
    sent: &[(&str, &str)],
    stored: Option<Stored>,
) -> Vec<Shown<F>> {
    let mut shown = vec![Shown {
        state: "Normal".to_string(),
        form: opened,
    }];
    if !sent.is_empty() {
        for (name, value) in sent {
            // The first value marks the form as sent: an empty one doesn't.
            refused.add_value(name, "x").add_value(name, value);
        }
        refused.is_valid().await;
        shown.push(Shown {
            state: "En erreur".to_string(),
            form: refused,
        });
    }
    if let Some((status, field, why)) = stored {
        let state = format!("Refusé par la base ({})", status.as_u16());
        refuse_saying(full.forms_mut(), field, why);
        shown.push(Shown { state, form: full });
    }
    for (_, field) in locked.forms_mut().fields_mut() {
        field.set_disabled(true, None);
    }
    shown.push(Shown {
        state: "Verrouillé".to_string(),
        form: locked,
    });
    shown
}

/// Gives the template the states of a form under `$name`.
macro_rules! show {
    ($page:ident, $name:literal, $sent:expr, $fill:expr) => {
        show!($page, $name, $sent, $fill, None);
    };
    ($page:ident, $name:literal, $sent:expr, $fill:expr, $stored:expr) => {
        let names = [
            $name,
            concat!($name, "_refused"),
            concat!($name, "_full"),
            concat!($name, "_locked"),
        ];
        let forms = four(&$page, names, $fill);
        let shown = in_every_state(forms, &$sent, $stored).await;
        $page.context.insert($name, &shown);
    };
}

fn named(options: &[(&str, &str)]) -> Vec<(String, String)> {
    options
        .iter()
        .map(|(value, label)| ((*value).to_string(), (*label).to_string()))
        .collect()
}

pub async fn forms_page(mut page: Page) -> Response {
    if !is_dev() {
        return StatusCode::NOT_FOUND.into_response();
    }

    page.context.insert("names", NAMES);

    show!(page, "network_name", [], |form: &mut NetworkName| {
        form.add_value("name", &t("dashboard.network_default_name"));
    });
    // `field_choices` gives a field the name of its column back: `sent_as` comes
    // after it.
    show!(
        page,
        "attached_server",
        [("guild_id", "1")],
        |form: &mut AttachedServer| {
            let servers = named(&[(SERVER, "Serveur d'essai")]);
            form.forms_mut().field_choices("guild_id", "", servers);
            sent_as(form.forms_mut(), "guild_id", "targetGuildId");
        }
    );
    show!(
        page,
        "news_channel",
        [("broadcast_channel_id", "1")],
        |form: &mut NewsChannel| {
            form.add_value("broadcast_channel_id", CHANNEL);
            let channels = named(&[(CHANNEL, "#annonces")]);
            form.forms_mut()
                .field_choices("broadcast_channel_id", "", channels);
            sent_as(form.forms_mut(), "broadcast_channel_id", "channelId");
        }
    );
    show!(
        page,
        "feedback",
        [("content", "Non")],
        |form: &mut Feedback| {
            form.add_value("guild_id", SERVER);
        }
    );
    show!(
        page,
        "new_card",
        [("title", "")],
        NewCard::on_board,
        Some((
            StatusCode::BAD_REQUEST,
            "title",
            tf("api.list_card_limit", &[500])
        ))
    );
    show!(page, "sub_task", [("title", "")], |form: &mut NewCard| form
        .under("carte"));
    show!(page, "mission", [("title", "")], NewCard::as_mission);
    show!(
        page,
        "card_comment",
        [("body", "")],
        |_: &mut CardComment| {}
    );
    show!(
        page,
        "changed_comment",
        [("body", "")],
        |form: &mut CardComment| {
            form.add_value("body", "Vu avec <@100000000000000003>.");
        }
    );
    show!(page, "bot_language", [], |form: &mut BotLanguage| {
        form.add_value("language", "fr");
        let languages = [("", "Automatique"), ("fr", "Français"), ("en", "Anglais")];
        form.forms_mut()
            .field_choices("language", "", named(&languages));
    });
    show!(
        page,
        "time_zone",
        [("timezone", "Mars/Olympus")],
        |form: &mut TimeZone| form.offer_zones("Europe/Paris")
    );
    show!(
        page,
        "channel_name",
        [("name", "")],
        |form: &mut ChannelName| {
            form.add_value("name", "ticket-0042");
        }
    );
    show!(
        page,
        "priority",
        [("priority", "CRITICAL")],
        |form: &mut Priority| {
            form.add_value("priority", "NORMAL");
        }
    );
    show!(
        page,
        "global_admin",
        [("userId", "123")],
        |_: &mut GlobalAdmin| {}
    );
    show!(page, "global_ban", [("userId", "")], |_: &mut GlobalBan| {});
    show!(
        page,
        "banned_word",
        [("word", "")],
        |_: &mut BannedWord| {},
        Some((
            StatusCode::CONFLICT,
            "word",
            t("api.banned_word_exists").into_owned()
        ))
    );
    show!(page, "moderator_note", [], |form: &mut ModeratorNote| {
        form.add_value("moderator_note", "Déjà averti, voir <#100000000000000002>.");
    });
    show!(
        page,
        "logbook_entry",
        [("content", "")],
        |_: &mut LogbookEntry| {}
    );

    show!(
        page,
        "chart_note",
        [("date_key", "2026-02-30"), ("label", "")],
        |form: &mut ChartNote| {
            form.add_value("date_key", "2026-03-14")
                .attr("date_key", "min", "2026-03-01")
                .attr("date_key", "max", "2026-03-31");
        },
        Some((
            StatusCode::CONFLICT,
            "label",
            t("api.annotation_limit").into_owned()
        ))
    );
    show!(
        page,
        "renamed_channel",
        [("name", "")],
        |_: &mut RenamedChannel| {}
    );
    show!(
        page,
        "renamed_open_channel",
        [("name", "")],
        |form: &mut RenamedOpenChannel| {
            form.add_value("name", "Salon de Kotbo");
        }
    );
    show!(
        page,
        "accepted_cap_mode",
        [("accepted_cap_mode", "NEVER")],
        |form: &mut AcceptedCapMode| {
            form.add_value("accepted_cap_mode", "TOTAL");
        }
    );
    show!(page, "reset", [("component", "?")], |form: &mut Reset| {
        form.add_value("component", "items")
            .attr("word", "pattern", "[Rr][Ee][Mm][Ee][Tt][Tt][Rr][Ee]")
            .placeholder("word", "REMETTRE");
    });
    show!(
        page,
        "guild_dissolution",
        [],
        |form: &mut GuildDissolution| {
            form.attr("word", "pattern", "Les Veilleurs");
        }
    );
    // An unknown value is corrected, not refused.
    show!(page, "linked_channel", [], |form: &mut MemberSettings| {
        form.add_value("mode", "BOTH")
            .add_value("relay_mode", "WEBHOOK");
        let fields = form.forms_mut();
        fields.field_choices("mode", "", named(&LINK_MODES));
        fields.field_choices("relay_mode", "", named(&LINK_WRITINGS));
        sent_as(fields, "relay_mode", "relayMode");
    });
    show!(
        page,
        "approved_candidate",
        [("discord_id", "")],
        |form: &mut ApprovedCandidate| {
            form.add_value("discord_id", ACCOUNT);
        }
    );
    show!(page, "refused_candidate", [], |_: &mut Refusal| {});
    show!(page, "failed_oral", [], |form: &mut Refusal| {
        let ask = t("dashboard.recruit_oral_fail_reason_ph");
        form.placeholder("rejection_reason", &ask);
    });
    show!(
        page,
        "shield_panel",
        [("shield_panel_channel_id", "1")],
        |form: &mut ShieldPanel| {
            let channels = named(&[(CHANNEL, "#equipe")]);
            form.forms_mut()
                .field_choices("shield_panel_channel_id", "", channels);
            sent_as(form.forms_mut(), "shield_panel_channel_id", "channelId");
        }
    );
    show!(
        page,
        "imported_role",
        [("discordRoleId", ""), ("grade", "")],
        |form: &mut ImportedRole| {
            form.add_value("grade", "Modérateur");
            let fields = form.forms_mut();
            fields.field_choices("discordRoleId", "", named(&[(ROLE, "Modération")]));
            fields.field_choices("grade", "", named(&[("Modérateur", "Modérateur")]));
        }
    );
    show!(
        page,
        "linked_account",
        [("user2_id", ACCOUNT)],
        |form: &mut LinkedAccount| {
            form.add_value("user1_id", ACCOUNT);
        }
    );
    show!(page, "ticket_closing", [], |_: &mut TicketClosing| {});
    show!(
        page,
        "server_plan",
        [("plan", "GOLD")],
        |form: &mut ServerPlan| {
            form.add_value("plan", "PRO");
            let plans = named(&[("FREE", "Gratuit"), ("PRO", "Pro")]);
            form.forms_mut().field_choices("plan", "", plans);
        }
    );
    show!(
        page,
        "subscription_move",
        [("targetGuildId", "123")],
        |_: &mut SubscriptionMove| {}
    );
    show!(
        page,
        "brand_server",
        [("guildId", "1")],
        |form: &mut BrandServer| {
            let servers = named(&[(SERVER, "Serveur d'essai")]);
            form.forms_mut().field_choices("guildId", "", servers);
        }
    );
    show!(
        page,
        "feedback_reply",
        [("content", "")],
        |_: &mut FeedbackReply| {}
    );
    show!(
        page,
        "achievement_grant",
        [("user_id", "123"), ("achievement_id", "?")],
        |form: &mut AchievementGrant| {
            let achievements = named(&[("pionnier", "Pionnier")]);
            form.forms_mut()
                .field_choices("achievement_id", "", achievements);
            sent_as(form.forms_mut(), "achievement_id", "achievementId");
        }
    );

    let bare_forms = bare_forms::by_theme(&page);
    page.context.insert("bare_forms", &bare_forms);

    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
