//! What the names of the channels and of the roles say of what they serve.
use runique::prelude::*;

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the pattern is valid")
}

macro_rules! patterns {
    ($($(#[$said:meta])* $name:ident = $written:literal;)*) => {
        $($(#[$said])* pub static $name: LazyLock<Regex> = LazyLock::new(|| pattern($written));)*
    };
}

patterns! {
    // Channels.
    TICKETS = r"(?i)ticket|support|assistance";
    OPEN_TICKET = r"(?i)^(ticket|🎫|support)[-_ ]";
    TICKET_PANEL = r"(?i)ouvrir|cr[ée]er|open|create";
    WELCOME = r"(?i)welcome|bienvenue|arriv|hello|entr[ée]e";
    ROLES = r"(?i)r[oô]les?|auto-?r[oô]le|reaction";
    LOGS = r"(?i)logs?|journal|audit";
    RULES = r"(?i)r[eè]gle|reglement|règlement|rules|charte|conditions";
    RANKS = r"(?i)level|niveau|rank|classement";
    ARRIVALS_OF_KOYA = r"(?i)bienvenue|welcome|arrivee|nouveaux";
    LOGS_OF_DYNO = r"(?i)dyno|mod-?logs?";
    LOGS_OF_BOUNSBOT = r"(?i)bouns|logs?|journal";
    LOGS_OF_RAIDPROTECT = r"(?i)raidprotect|logs?|surveillance";
    // Roles.
    LEVEL_ROLE = r"(?i)^(niveau|level|lvl)\s*[0-9]+";
    LEVEL_IN_ROLE = r"(?i)^(?:niveau|level|lvl)\W{0,3}([0-9]{1,3})\b";
    STAFF_ROLE = r"(?i)mod|admin|staff|resp|helper|support";
    // Messages.
    WELCOME_WORDS = r"(?i)bienvenu|welcome|nous rejoint|a rejoint|joined|arriv";
    TICKET_WORDS = r"(?i)ticket|support|assistance|contact|aide|help|open|ouvrir";
    MEMBER_MENTION = r"<@!?[0-9]+>";
    ROLE_MENTION = r"<@&([0-9]+)>";
    MEMBER_COUNT = r"(?i)\b[0-9][0-9\s.,]*\s*(?:è?[me]{2}|er|ère|st|nd|rd|th)?\s+(membres?|members?)\b";
    EMOJI = r"<a?:\w+:[0-9]+>|\p{Extended_Pictographic}(?:\u{FE0F}|\u{200D}\p{Extended_Pictographic})*";
    SERVER_EMOJI = r"^<a?:\w+:([0-9]+)>$";
    /// Discord signs the address of its files, and the signature ends in a few hours.
    EXPIRING_PICTURE = r"(?i)^https://(?:cdn\.discordapp\.com|media\.discordapp\.net)/";
    NUMBERED_LINE = r"(?i)^(?:art(?:icle)?\.?\s*)?[0-9]{1,2}\s*[.)\-–:]\s*(.+)$";
    BOLD_LINE = r"^(?:\*\*|__)(.+?)(?:\*\*|__)\s*:?\s*(.*)$";
}
