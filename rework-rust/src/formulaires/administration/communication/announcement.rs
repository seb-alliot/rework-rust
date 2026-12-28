//! `/admin/broadcast`: an announcement to every server, sent, tried or kept as a
//! template, and the channels it goes through. The bot's route (`admin.ts`) and
//! `administration::communication::broadcast::templates` hold the limits.
use form_shared::page_form::{
    Sent::{Lines, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

page_form!(
    /// `name` is that of a template. `compose.js` writes the options of the poll one a
    /// line, and the dates as instants: only the browser knows its time zone.
    Announcement,
    "announcement",
    &[
        ("name", WordsIfAny),
        ("title", WordsIfAny),
        ("message", Words),
        ("color", WordsIfAny),
        ("thumbnailUrl", WordsIfAny),
        ("imageUrl", WordsIfAny),
        ("footerText", WordsIfAny),
        ("translations.en.title", WordsIfAny),
        ("translations.en.message", Words),
        ("translations.en.footerText", WordsIfAny),
        ("poll", Toggle),
        ("pollOptions", Lines),
        ("feedback", Toggle),
        ("feedbackLabel", WordsIfAny),
        ("pollClosesAt", WordsIfAny),
        ("later", Toggle),
        ("scheduledAt", WordsIfAny),
    ],
);

page_form!(
    /// The announcement channel in one language.
    BroadcastSource,
    "broadcast_source",
    &[("guildId", WordsOrNull), ("channelId", WordsOrNull)],
);

page_form!(
    /// The channel of one server, empty for none.
    BroadcastChannel,
    "broadcast_channel",
    &[("channelId", WordsOrNull)],
);
