//! The cards of the tabs of `AutoMod.svelte` that save `/automod`: the bot's
//! filters, Discord's, the security of the server and the exceptions. Each tab
//! is columns of cards, as the Svelte page lays them out. A filter turned off
//! by the switch of its card hides its settings.
use super::super::settings_cards::{
    Card, Config, Field, Label, Labels, Row, Tick, choice, fields, ids, is_on, lines, listed,
    lowercase_lines, many, note, number, place, switch, when, whole,
};
use runique::prelude::*;

use crate::pages::dashboard::shared::{form_choices::Choice, translated_texts::text};

const SPAM_ACTIONS: Labels = &[
    ("WARN", "am_action_warn"),
    ("TIMEOUT", "am_action_timeout_10"),
];
const LINK_ACTIONS: Labels = &[
    ("DELETE_AND_WARN", "am_action_delete_warn"),
    ("DELETE_ONLY", "am_action_delete_silent"),
    ("CENSOR", "am_action_censor"),
];
const HATE_ACTIONS: Labels = &[
    ("DELETE_AND_WARN", "am_action_delete_warn"),
    ("DELETE_ONLY", "am_action_delete_silent"),
    ("TIMEOUT", "am_action_block_timeout"),
];
const GHOST_ACTIONS: Labels = &[
    ("ALERT", "am_ghostping_action_alert"),
    ("WARN", "am_ghostping_action_warn"),
];
const EVERYONE_ACTIONS: Labels = &[
    ("DELETE_ONLY", "am_everyone_delete_only"),
    ("DELETE_AND_WARN", "am_everyone_delete_warn"),
    ("TIMEOUT", "am_everyone_timeout"),
];
const WORD_ACTIONS: Labels = &[
    ("BLOCK", "am_action_block"),
    ("TIMEOUT", "am_action_block_timeout"),
    ("ALERT", "am_action_alert_only"),
    ("CENSOR", "am_action_censor"),
];
const BOT_ACTIONS: Labels = &[("KICK", "am_antibot_kick"), ("BAN", "am_antibot_ban")];
/// The symbols of `@kotbo/shared` (`HATE_SYMBOLS`): id, sign, whether it is
/// also religious.
const HATE_SYMBOLS: [(&str, &str, bool); 5] = [
    ("swastika", "卐", true),
    ("manji", "卍", true),
    ("svasti_tibetan", "࿕", true),
    ("ss_runes", "ᛋᛋ", false),
    ("ss_lightning", "ϟϟ", false),
];

/// The cards of a tab, in columns, then those as wide as the page.
#[derive(Serialize)]
pub struct Tab {
    pub columns: Vec<Vec<Card>>,
    pub below: Vec<Card>,
}

impl Tab {
    fn of(columns: Vec<Vec<Card>>) -> Self {
        Self {
            columns,
            below: Vec::new(),
        }
    }

    pub fn cards(&mut self) -> impl Iterator<Item = &mut Vec<Card>> {
        self.columns
            .iter_mut()
            .chain(std::iter::once(&mut self.below))
    }
}

/// What the cards offer, and who may change what.
pub struct Offered<'a> {
    pub channels: &'a [Choice],
    pub places: &'a [Choice],
    pub roles: &'a [Choice],
    /// Only the owner of the server changes the anti-bot and the admin lock.
    pub is_owner: bool,
    /// The address of the simulator, to which `?rule=` is added.
    pub simulator: String,
    pub admin_requests: String,
    pub anti_raid: String,
}

/// Its duration, shown while `action` is a timeout.
fn timeout(config: &Config, name: &'static str, action: &'static str) -> Row {
    let mut row = fields(
        1,
        vec![number(
            config,
            name,
            "am_timeout_duration_sec",
            5,
            2_419_200,
            "",
        )],
    );
    if let Row::Fields { when: shown, .. } = &mut row {
        *shown = when(action, "TIMEOUT");
    }
    row
}

fn censor_hint(action: &'static str) -> Row {
    note("am_action_censor_hint", "hint", when(action, "CENSOR"))
}

fn one(field: Field) -> Row {
    fields(1, vec![field])
}

pub fn bot(config: &Config, offered: &Offered) -> Tab {
    let test = |rule: &str| format!("{}?rule={rule}", offered.simulator);
    let mut group = fields(
        2,
        vec![
            number(
                config,
                "spamGroupSlowmodeSeconds",
                "am_spam_group_slowmode",
                1,
                21_600,
                "",
            ),
            number(
                config,
                "spamGroupSlowmodeMinutes",
                "am_spam_group_duration",
                1,
                1_440,
                "",
            ),
        ],
    );
    let mut preventive = fields(
        2,
        vec![
            number(
                config,
                "preventiveSlowmodeMsgThreshold",
                "amx_slowmode_msgs",
                3,
                200,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeMinUsers",
                "amx_slowmode_users",
                2,
                50,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeWindowSec",
                "amx_slowmode_window",
                2,
                120,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeSeconds",
                "amx_slowmode_seconds",
                1,
                21_600,
                "",
            ),
            number(
                config,
                "preventiveSlowmodeMinutes",
                "amx_slowmode_minutes",
                1,
                1_440,
                "",
            ),
        ],
    );
    for (row, switch_name) in [
        (&mut group, "spamGroupSlowmodeEnabled"),
        (&mut preventive, "preventiveSlowmodeEnabled"),
    ] {
        if let Row::Fields { when: shown, .. } = row {
            *shown = when(switch_name, "on");
        }
    }
    let spam = Card::new(text("am_spam_title"), "", "clock", Vec::new())
        .switched(
            config,
            "spamEnabled",
            vec![
                fields(
                    2,
                    vec![
                        number(config, "spamLimit", "am_spam_max_messages", 2, 20, ""),
                        number(config, "spamIntervalSeconds", "am_spam_interval", 1, 30, ""),
                    ],
                ),
                one(choice(
                    config,
                    "spamAction",
                    "am_spam_action_label",
                    SPAM_ACTIONS,
                    "",
                )),
                switch(
                    config,
                    "spamGroupSlowmodeEnabled",
                    "am_spam_group_title",
                    "am_spam_group_desc",
                ),
                group,
                switch(
                    config,
                    "preventiveSlowmodeEnabled",
                    "amx_slowmode",
                    "amx_slowmode_desc",
                ),
                preventive,
            ],
        )
        .tested(test("spam"));
    let links = Card::new(text("am_links_title"), "", "link", Vec::new())
        .switched(
            config,
            "linksEnabled",
            vec![
                one(choice(
                    config,
                    "linksAction",
                    "am_links_action_label",
                    LINK_ACTIONS,
                    "",
                )),
                censor_hint("linksAction"),
                one(Field::Range {
                    name: "linksLevel",
                    label: text("am_links_level_label"),
                    value: whole(config, "linksLevel").unwrap_or(1),
                    min: 0,
                    max: 2,
                    steps: vec![
                        text("am_links_level_0"),
                        text("am_links_level_1"),
                        text("am_links_level_2"),
                    ],
                    helps: vec![
                        Label {
                            text: text("am_links_level_0_hint"),
                            when: when("linksLevel", "0"),
                        },
                        Label {
                            text: text("am_links_level_1_hint"),
                            when: when("linksLevel", "1"),
                        },
                        Label {
                            text: text("am_links_level_2_hint"),
                            when: when("linksLevel", "2"),
                        },
                    ],
                }),
                one(lowercase_lines(
                    config,
                    "linksWhitelist",
                    "am_links_whitelist_label",
                    "github.com\ngoogle.com",
                    "",
                )),
            ],
        )
        .tested(test("links"));
    let allowed = listed(config, "hateSymbolsAllowed");
    let hate = Card::new(text("am_hate_title"), "am_hate_desc", "shield", Vec::new()).switched(
        config,
        "hateSymbolsEnabled",
        vec![
            one(choice(
                config,
                "hateSymbolsAction",
                "am_action_label",
                HATE_ACTIONS,
                "",
            )),
            Row::Boxes {
                title: text("am_hate_allowed_label"),
                help: text("am_hate_allowed_hint"),
                unlisted: "hateSymbolsAllowed",
                boxes: HATE_SYMBOLS
                    .iter()
                    .map(|&(id, sign, religious)| Tick {
                        name: id.to_string(),
                        label: format!("{sign}  {}", text(&format!("am_hate_sym_{id}"))),
                        help: if religious {
                            text("am_hate_religious")
                        } else {
                            String::new()
                        },
                        is_on: !allowed.iter().any(|allowed| allowed == id),
                    })
                    .collect(),
                when: None,
            },
        ],
    );
    let caps = Card::new(text("am_caps_title"), "", "type", Vec::new())
        .switched(
            config,
            "capsEnabled",
            vec![fields(
                2,
                vec![
                    number(
                        config,
                        "capsThresholdPercent",
                        "am_caps_threshold",
                        20,
                        100,
                        "",
                    ),
                    number(config, "capsMinLength", "am_caps_minlength", 4, 1_000, ""),
                ],
            )],
        )
        .tested(test("caps"));
    // When it is off, a sentence says so.
    let limited = |title: &str,
                   icon: &'static str,
                   name: &'static str,
                   limit: &'static str,
                   off: &str,
                   rule: &str| {
        Card::new(
            text(title),
            "",
            icon,
            vec![note(off, "hint", when(name, ""))],
        )
        .switched(
            config,
            name,
            vec![one(number(
                config,
                limit,
                "am_limit_per_message",
                1,
                1_000,
                "",
            ))],
        )
        .tested(test(rule))
    };
    let emojis = limited(
        "am_emojis_title",
        "smile",
        "emojisEnabled",
        "emojisLimit",
        "am_emojis_disabled",
        "emojis",
    );
    let mentions = limited(
        "am_mentions_title",
        "user",
        "mentionsEnabled",
        "mentionsLimit",
        "am_mentions_disabled",
        "mentions",
    );
    let ghost = Card::new(
        text("am_ghostping_title"),
        "am_ghostping_desc",
        "ghost",
        vec![note("am_ghostping_cache_warning", "warning", None)],
    )
    .switched(
        config,
        "ghostPingEnabled",
        vec![one(choice(
            config,
            "ghostPingAction",
            "am_sanction_label",
            GHOST_ACTIONS,
            "",
        ))],
    );
    let everyone = Card::new(
        text("am_everyone_title"),
        "am_everyone_desc",
        "shield-alert",
        Vec::new(),
    )
    .switched(
        config,
        "antiEveryoneEnabled",
        vec![one(choice(
            config,
            "antiEveryoneAction",
            "am_sanction_label",
            EVERYONE_ACTIONS,
            "",
        ))],
    )
    .tested(test("everyone"));
    Tab::of(vec![
        vec![spam, links, hate, caps],
        vec![emojis, mentions, ghost, everyone],
    ])
}

/// The rules Kotbo writes in Discord's own AutoMod.
pub fn discord(config: &Config, offered: &Offered) -> Tab {
    let words = Card::new(
        text("am_customwords_title"),
        "am_customwords_desc",
        "filter",
        Vec::new(),
    )
    .switched(
        config,
        "customWordsEnabled",
        vec![
            one(choice(
                config,
                "customWordsAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("customWordsAction"),
            timeout(config, "customWordsTimeoutSec", "customWordsAction"),
            one(lowercase_lines(
                config,
                "customWords",
                "am_customwords_list_label",
                "am_ph_words_example",
                "am_customwords_wildcard_hint",
            )),
            one(lowercase_lines(
                config,
                "customWordsAllowList",
                "am_customwords_allow_label",
                "",
                "",
            )),
        ],
    )
    .tested(format!("{}?rule=keywords", offered.simulator));
    let profanity = Card::new(
        text("am_profanity_title"),
        "am_profanity_desc",
        "shield-x",
        Vec::new(),
    )
    .switched(
        config,
        "profanityEnabled",
        vec![
            Row::Boxes {
                title: text("am_profanity_categories"),
                help: String::new(),
                unlisted: "",
                boxes: [
                    ("profanityPresetProfanity", "am_profanity_cat_insults"),
                    ("profanityPresetSexual", "am_profanity_cat_sexual"),
                    ("profanityPresetSlurs", "am_profanity_cat_slurs"),
                ]
                .into_iter()
                .map(|(name, label)| Tick {
                    name: name.to_string(),
                    label: text(label),
                    help: text(&format!("{label}_desc")),
                    is_on: is_on(config, name),
                })
                .collect(),
                when: None,
            },
            one(choice(
                config,
                "profanityAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("profanityAction"),
            timeout(config, "profanityTimeoutSec", "profanityAction"),
            one(lowercase_lines(
                config,
                "profanityAllowList",
                "am_profanity_allow_label",
                "am_ph_profanity_allow_example",
                "",
            )),
        ],
    );
    let invites = Card::new(
        text("am_invitefilter_title"),
        "am_invitefilter_desc",
        "user-plus",
        Vec::new(),
    )
    .switched(
        config,
        "inviteFilterEnabled",
        vec![
            one(choice(
                config,
                "inviteFilterAction",
                "am_action_label",
                WORD_ACTIONS,
                "",
            )),
            censor_hint("inviteFilterAction"),
            timeout(config, "inviteFilterTimeoutSec", "inviteFilterAction"),
            one(lines(
                config,
                "inviteFilterAllowedGuilds",
                "am_invitefilter_allowed_label",
                "am_ph_invite_codes_example",
                "am_invitefilter_allowed_hint",
            )),
        ],
    );
    Tab::of(vec![vec![words], vec![profanity], vec![invites]])
}

/// What only the owner of the server changes: the anti-bot and the admin lock.
pub fn security(config: &Config, offered: &Offered) -> Tab {
    let locked = !offered.is_owner;
    let owner_only = |key: &str| {
        if locked {
            vec![note(key, "warning", None)]
        } else {
            Vec::new()
        }
    };
    let mut bot_rows = owner_only("am_antibot_owner_only");
    bot_rows.extend([
        note("am_antibot_desc", "hint", None),
        one(many(
            config,
            "antiBotRoleIds",
            "amx_bot_roles",
            offered.roles,
            "amx_add_bot_role",
            "amx_bot_roles_desc",
        )),
    ]);
    let anti_bot = Card::new(text("am_antibot_title"), "", "shield-check", bot_rows)
        .switched(
            config,
            "antiBotEnabled",
            vec![
                one(choice(
                    config,
                    "antiBotAction",
                    "am_antibot_action_label",
                    BOT_ACTIONS,
                    "",
                )),
                one(ids(
                    config,
                    "antiBotBypassUsers",
                    "am_antibot_bypass_title",
                    "am_antibot_user_id_placeholder",
                    "am_antibot_bypass_desc",
                )),
                note("am_antibot_notice", "hint", None),
            ],
        )
        .locked(locked);
    let mut channel = place(
        config,
        "adminLockNotifyChannelId",
        "am_adminlock_notify_channel",
        offered.channels,
        "am_adminlock_notify_channel_desc",
    );
    // Without one, the requests go to the channel of the logs.
    if let Field::Choice { options, .. } = &mut channel
        && let Some(none) = options.first_mut()
    {
        none.label = text("am_adminlock_default_log_channel");
    }
    let mut burst = fields(
        2,
        vec![
            number(config, "burstSuspendFastLimit", "am_burst_fast", 1, 100, ""),
            number(
                config,
                "burstSuspendFastWindowSec",
                "am_burst_window",
                1,
                3_600,
                "",
            ),
            number(config, "burstSuspendSlowLimit", "am_burst_slow", 1, 500, ""),
            number(
                config,
                "burstSuspendSlowWindowSec",
                "am_burst_window",
                1,
                3_600,
                "",
            ),
        ],
    );
    if let Row::Fields { when: shown, .. } = &mut burst {
        *shown = when("burstSuspendEnabled", "on");
    }
    let mut lock_rows = owner_only("am_adminlock_owner_only");
    lock_rows.push(Row::Note {
        text: format!(
            "{} {}",
            text("am_adminlock_desc_before"),
            text("am_adminlock_desc_after")
        ),
        level: "hint",
        when: None,
    });
    let admin_lock = Card::new(text("am_admin_lock"), "", "lock", lock_rows)
        .switched(
            config,
            "adminLockEnabled",
            vec![
                Row::Link {
                    text: text("am_adminlock_view_requests"),
                    description: String::new(),
                    href: offered.admin_requests.clone(),
                    icon: "inbox",
                    when: None,
                },
                one(many(
                    config,
                    "adminLockSecurityRoleIds",
                    "am_adminlock_security_roles",
                    offered.roles,
                    "am_adminlock_add_role_placeholder",
                    "am_adminlock_security_roles_desc",
                )),
                one(channel),
                switch(
                    config,
                    "burstSuspendEnabled",
                    "am_burst_title",
                    "am_burst_desc",
                ),
                burst,
                note("am_adminlock_notice", "hint", None),
            ],
        )
        .locked(locked);
    let moved = Card::new(
        String::new(),
        "",
        "",
        vec![Row::Link {
            text: text("amx_moved_title"),
            description: text("amx_moved_desc"),
            href: offered.anti_raid.clone(),
            icon: "shield-alert",
            when: None,
        }],
    );
    Tab {
        columns: vec![vec![anti_bot], vec![admin_lock]],
        below: vec![moved],
    }
}

/// The roles and channels the filters leave alone.
pub fn exceptions(config: &Config, offered: &Offered) -> Tab {
    Tab::of(vec![vec![Card::new(
        text("am_exceptions_title"),
        "",
        "unlock",
        vec![fields(
            2,
            vec![
                many(
                    config,
                    "bypassRoles",
                    "am_exempt_roles",
                    offered.roles,
                    "am_add_role_placeholder",
                    "",
                ),
                many(
                    config,
                    "bypassChannels",
                    "am_exempt_channels",
                    offered.places,
                    "am_add_channel_placeholder",
                    "",
                ),
            ],
        )],
    )]])
}
