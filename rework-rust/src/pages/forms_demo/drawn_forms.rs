//! The forms the page shows in every state, each filled as its own page does.
use runique::{
    http::request::Request as Page,
    prelude::{FormAccess, RuniqueForm, StatusCode},
    translation::{t, tf},
};

use crate::{
    page_texts::shown,
    shown_states::{four, in_every_state, named, show},
};
use form_shared::name_field_as;
use forms_administration::{
    AchievementGrant, BrandServer, FeedbackReply, GlobalAdmin, GlobalBan, ServerPlan,
    SubscriptionMove,
};
use forms_channels_management::{RenamedChannel, RenamedOpenChannel};
use forms_linked_channels::MemberSettings;
use forms_network::{AttachedServer, NetworkName};
use forms_nicknames::BannedWord;
use forms_server_settings::{BotLanguage, TimeZone};
use forms_shield_panel::ShieldPanel;
use forms_updates::{Feedback, NewsChannel};
use guild_analytics::formulaires::ChartNote;
use guild_doing_lists::formulaires::{CardComment, NewCard};
use guild_members::formulaires::{LinkedAccount, ModeratorNote};
use guild_recruitment::formulaires::{ApprovedCandidate, Refusal};
use guild_staff::formulaires::ImportedRole;
use guild_tickets::formulaires::{ChannelName, Priority, TicketClosing};
use guild_tutoring::formulaires::LogbookEntry;

const SERVER: &str = "100000000000000001";
const CHANNEL: &str = "100000000000000002";
const ACCOUNT: &str = "100000000000000003";
const ROLE: &str = "100000000000000004";

const LINK_MODES: [(&str, &str); 3] = [
    ("BOTH", "both_ways"),
    ("SEND_ONLY", "send_only"),
    ("RECEIVE_ONLY", "receive_only"),
];
const LINK_WRITINGS: [(&str, &str); 2] = [("WEBHOOK", "webhook"), ("EMBED", "embed")];

/// Those of a server and its lists of tasks.
pub async fn show_server_forms(page: &mut Page) {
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
            let servers = named(&[(SERVER, "test_server")]);
            form.forms_mut().field_choices("guild_id", "", servers);
            name_field_as(form.forms_mut(), "guild_id", "targetGuildId");
        }
    );
    show!(
        page,
        "news_channel",
        [("broadcast_channel_id", "1")],
        |form: &mut NewsChannel| {
            form.add_value("broadcast_channel_id", CHANNEL);
            let channels = named(&[(CHANNEL, "announcements_channel")]);
            form.forms_mut()
                .field_choices("broadcast_channel_id", "", channels);
            name_field_as(form.forms_mut(), "broadcast_channel_id", "channelId");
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
            form.add_value("body", &shown("discussed_with"));
        }
    );
    show!(page, "bot_language", [], |form: &mut BotLanguage| {
        form.add_value("language", "fr");
        let languages = [("", "automatic"), ("fr", "french"), ("en", "english")];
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
}

/// Those of the console and of the moderation.
pub async fn show_moderation_forms(page: &mut Page) {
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
        form.add_value("moderator_note", &shown("already_warned_see"));
    });
    show!(
        page,
        "logbook_entry",
        [("content", "")],
        |_: &mut LogbookEntry| {}
    );
}

/// Those of the statistics, of the channels and of the candidates.
pub async fn show_channel_forms(page: &mut Page) {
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
            form.add_value("name", &shown("channel_of_kotbo"));
        }
    );
    // An unknown value is corrected, not refused.
    show!(page, "linked_channel", [], |form: &mut MemberSettings| {
        form.add_value("mode", "BOTH")
            .add_value("relay_mode", "WEBHOOK");
        let fields = form.forms_mut();
        fields.field_choices("mode", "", named(&LINK_MODES));
        fields.field_choices("relay_mode", "", named(&LINK_WRITINGS));
        name_field_as(fields, "relay_mode", "relayMode");
    });
    show!(
        page,
        "approved_candidate",
        [("discord_id", "")],
        |form: &mut ApprovedCandidate| {
            form.add_value("discord_id", ACCOUNT);
        }
    );
}

/// Those of the staff, of the tickets, then the rest of the console.
pub async fn show_team_forms(page: &mut Page) {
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
            let channels = named(&[(CHANNEL, "team_channel")]);
            form.forms_mut()
                .field_choices("shield_panel_channel_id", "", channels);
            name_field_as(form.forms_mut(), "shield_panel_channel_id", "channelId");
        }
    );
    show!(
        page,
        "imported_role",
        [("discordRoleId", ""), ("grade", "")],
        |form: &mut ImportedRole| {
            let grade = shown("moderator");
            form.add_value("grade", &grade);
            let fields = form.forms_mut();
            fields.field_choices("discordRoleId", "", named(&[(ROLE, "moderation")]));
            fields.field_choices("grade", "", named(&[(&*grade, "moderator")]));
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
            let plans = named(&[("FREE", "free"), ("PRO", "pro")]);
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
            let servers = named(&[(SERVER, "test_server")]);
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
            let achievements = named(&[("pionnier", "pioneer")]);
            form.forms_mut()
                .field_choices("achievement_id", "", achievements);
            name_field_as(form.forms_mut(), "achievement_id", "achievementId");
        }
    );
}
