//! The sections of the settings and the fields each of them holds.

/// A section: `(id, icon, label)`.
pub(super) type Section = (&'static str, &'static str, &'static str);

/// The sections, by space: `(id, label, sections)`.
pub(super) const SPACES: [(&str, &str, &[Section]); 3] = [
    (
        "operation",
        "tkc2_space_functioning",
        &[
            ("channels", "users", "e1_tickets_sec_channels_title"),
            ("gatekeeping", "shield", "e1_tickets_sec_gatekeeping_title"),
            ("quotas", "sliders-horizontal", "tq_title"),
            ("sla", "clock", "th_sla_section_title"),
            ("inactivity", "bell", "e1_tickets_sec_inactivity_title"),
            ("hours", "clock", "tkh_section_title"),
            ("ai", "sparkles", "tkai_section_title"),
            ("kb", "file-text", "kbl_section_title"),
        ],
    ),
    (
        "messages",
        "tkc2_space_messages",
        &[
            ("embed", "message-square", "e1_tickets_sec_embed_title"),
            ("welcome", "sparkles", "e1_tickets_sec_welcome_title"),
            ("recording", "info", "tn_section_title"),
            ("satisfaction", "star", "e1_tickets_sec_satisfaction_title"),
        ],
    ),
    (
        "beyond",
        "tkc2_space_beyond",
        &[
            ("archive", "archive", "e1_tickets_cfg_archive_title"),
            ("storage", "archive", "tks_section_title"),
            ("github", "link", "tkgh_section_title"),
            ("external", "link", "tkc2_external_title"),
        ],
    ),
];

pub(super) const TYPES: &str = "types";

/// Texts of the fields, empty when nothing was saved.
pub(super) const TEXTS: [&str; 29] = [
    "ticketOutOfHoursMessage",
    "ticketCategoryId",
    "ticketLogChannelId",
    "ticketStaffRoleId",
    "ticketChannelId",
    "ticketEmbedTitle",
    "ticketEmbedDesc",
    "ticketEmbedButtonText",
    "ticketDmRelayChannelId",
    "ticketInactivityMessage",
    "ticketStaffReminderChannelId",
    "ticketSatisfactionCommentQuestion",
    "ticketSatisfactionLogChannelId",
    "ticketApprovalChannelId",
    "ticketArchiveCategoryId",
    "ticketRecordingNoticeText",
    "ticketWebSlug",
    "ticketInboundEmailAddress",
    "ticketInboundEmailSecret",
    "ticketEmbedThumbnail",
    "ticketEmbedImage",
    "ticketEmbedFooter",
    "ticketEmbedAuthorName",
    "ticketEmbedAuthorIcon",
    "ticketWelcomeTitle",
    "ticketWelcomeDesc",
    "ticketWelcomeThumbnail",
    "ticketWelcomeImage",
    "ticketWelcomeFooter",
];

/// Texts with a value of their own when none was saved.
pub(super) const NAMED: [(&str, &str); 8] = [
    ("ticketOutOfHoursMode", "NOTICE"),
    ("ticketTranscriptEnd", "DELETION"),
    ("ticketEmbedColor", "#5865F2"),
    ("ticketWelcomeColor", "#5865F2"),
    ("ticketMode", "CHANNEL"),
    ("ticketOverclaimPermission", "ANY"),
    ("ticketStaffReminderTarget", "TICKET"),
    ("ticketQuotaStaffLoadMode", "OFF"),
];

/// Switches, and whether they are on when nothing was saved.
pub(super) const SWITCHES: [(&str, bool); 30] = [
    ("ticketAutoAssignEnabled", false),
    ("ticketInactivityCloseEnabled", false),
    ("ticketAiEnabled", false),
    ("ticketAiAutoReplyEnabled", false),
    ("ticketKbSuggestEnabled", false),
    ("ticketTranscriptSkipClosed", false),
    ("ticketTranscriptDmOpener", true),
    ("ticketTranscriptDmStaff", true),
    ("ticketPanelShowTypes", true),
    ("ticketSlaAlertsEnabled", false),
    ("ticketSlaEscalatePriority", true),
    ("ticketAllowOverclaim", true),
    ("ticketAutoClaimOnReply", false),
    ("ticketInactivityEnabled", false),
    ("ticketStaffReminderEnabled", false),
    ("ticketSatisfactionCommentEnabled", true),
    ("ticketSatisfactionLogAnonymous", false),
    ("ticketLockUntilClaim", false),
    ("ticketApprovalEnabled", false),
    ("ticketArchiveKeepOpenerView", false),
    ("ticketHistoryPanelEnabled", true),
    ("ticketSelfReopenEnabled", true),
    ("ticketSelfDeleteEnabled", false),
    ("ticketQuotaOpenEnabled", false),
    ("ticketQuotaCooldownEnabled", false),
    ("ticketQuotaPeriodEnabled", false),
    ("ticketQuotaReopenEnabled", false),
    ("ticketRecordingNoticeEnabled", true),
    ("ticketWebFormEnabled", false),
    ("ticketInboundEmailEnabled", false),
];

/// Numbers, and theirs when none was saved; `None`: left empty.
pub(super) const NUMBERS: [(&str, Option<i64>); 14] = [
    ("ticketInactivityCloseHours", Some(24)),
    ("ticketApprovalsRequired", Some(1)),
    ("ticketInactivityHours", Some(24)),
    ("ticketStaffReminderMinutes", Some(60)),
    ("ticketSatisfactionCommentTimeout", Some(120)),
    ("ticketQuotaOpenMax", Some(1)),
    ("ticketQuotaCooldownMinutes", Some(30)),
    ("ticketQuotaPeriodMax", Some(5)),
    ("ticketQuotaPeriodHours", Some(24)),
    ("ticketQuotaStaffLoadMax", Some(5)),
    ("ticketQuotaReopenMax", Some(3)),
    ("ticketRecordingNoticeSeconds", Some(10)),
    ("ticketSlaFirstResponseMinutes", None),
    ("ticketSlaResolutionHours", None),
];
