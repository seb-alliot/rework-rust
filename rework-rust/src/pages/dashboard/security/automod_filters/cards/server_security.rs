//! The security of the server and the exceptions.
use super::{Offered, Tab, single_field_row};
use page_settings_cards::{
    Card, Config, Field, Labels, Row, choice, fields, ids, note, number, several_choices_field,
    shown_when, single_choice_field, switch,
};
use tools::writing::translated_texts::text;

const BOT_ACTIONS: Labels = &[("KICK", "am_antibot_kick"), ("BAN", "am_antibot_ban")];

/// What only the owner of the server changes: the anti-bot and the admin lock.
pub fn security(config: &Config, offered: &Offered) -> Tab {
    Tab {
        columns: vec![
            vec![anti_bot(config, offered)],
            vec![admin_lock(config, offered)],
        ],
        below: vec![moved(offered)],
    }
}

fn owner_only(locked: bool, key: &str) -> Vec<Row> {
    if locked {
        vec![note(key, "warning", None)]
    } else {
        Vec::new()
    }
}

fn anti_bot(config: &Config, offered: &Offered) -> Card {
    let locked = !offered.is_owner;
    let mut bot_rows = owner_only(locked, "am_antibot_owner_only");
    bot_rows.extend([
        note("am_antibot_desc", "hint", None),
        single_field_row(several_choices_field(
            config,
            "antiBotRoleIds",
            "amx_bot_roles",
            offered.roles,
            "amx_add_bot_role",
            "amx_bot_roles_desc",
        )),
    ]);
    Card::new(text("am_antibot_title"), "", "shield-check", bot_rows)
        .switched(
            config,
            "antiBotEnabled",
            vec![
                single_field_row(choice(
                    config,
                    "antiBotAction",
                    "am_antibot_action_label",
                    BOT_ACTIONS,
                    "",
                )),
                single_field_row(ids(
                    config,
                    "antiBotBypassUsers",
                    "am_antibot_bypass_title",
                    "am_antibot_user_id_placeholder",
                    "am_antibot_bypass_desc",
                )),
                note("am_antibot_notice", "hint", None),
            ],
        )
        .locked(locked)
}

fn admin_lock(config: &Config, offered: &Offered) -> Card {
    let locked = !offered.is_owner;
    let mut channel = single_choice_field(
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
    let mut lock_rows = owner_only(locked, "am_adminlock_owner_only");
    lock_rows.push(Row::Note {
        text: format!(
            "{} {}",
            text("am_adminlock_desc_before"),
            text("am_adminlock_desc_after")
        ),
        level: "hint",
        when: None,
    });
    // Shown with the lock off too: it is about the grades of the staff.
    lock_rows.push(switch(
        config,
        "adminLockStaffGrantAdmin",
        "am_adminlock_staff_grant",
        "am_adminlock_staff_grant_desc",
    ));
    Card::new(text("am_admin_lock"), "", "lock", lock_rows)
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
                single_field_row(several_choices_field(
                    config,
                    "adminLockSecurityRoleIds",
                    "am_adminlock_security_roles",
                    offered.roles,
                    "am_adminlock_add_role_placeholder",
                    "am_adminlock_security_roles_desc",
                )),
                single_field_row(channel),
                switch(
                    config,
                    "burstSuspendEnabled",
                    "am_burst_title",
                    "am_burst_desc",
                ),
                burst_limits(config),
                note("am_adminlock_notice", "hint", None),
            ],
        )
        .locked(locked)
}

/// How many bans in how long suspend a moderator, shown while it is on.
fn burst_limits(config: &Config) -> Row {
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
        *shown = shown_when("burstSuspendEnabled", "on");
    }
    burst
}

/// Where the settings against the raids went.
fn moved(offered: &Offered) -> Card {
    Card::new(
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
    )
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
                several_choices_field(
                    config,
                    "bypassRoles",
                    "am_exempt_roles",
                    offered.roles,
                    "am_add_role_placeholder",
                    "",
                ),
                several_choices_field(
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
