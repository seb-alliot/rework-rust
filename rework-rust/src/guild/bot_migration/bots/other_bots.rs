//! The bots that do nothing Kotbo does, by key, name and account names: the page says who
//! they are instead of leaving them for the staff to look up.

pub static OTHER_BOTS: [(&str, &str, &[&str]); 19] = [
    ("dfr", "DFR", &["dfr", "dfr.gg", "discord fr"]),
    (
        "french-gg",
        "French.gg",
        &["french.gg", "frenchgg", "french gg"],
    ),
    (
        "date-du-jour",
        "La Date du Jour",
        &["la date du jour", "date du jour", "datedujour"],
    ),
    ("disboard", "DISBOARD", &["disboard", "disboard org"]),
    (
        "dbots-bump",
        "Bots de bump",
        &[
            "discadia",
            "discordservers",
            "dsme",
            "disforge",
            "dl",
            "bot dl",
            "discordl",
            "discordl org",
        ],
    ),
    (
        "music",
        "Bot de musique",
        &[
            "lofi radio",
            "lofi",
            "hydra",
            "jockie music",
            "jockie",
            "rythm",
            "groovy",
            "fredboat",
            "chip",
            "green bot",
        ],
    ),
    (
        "giveawaybot",
        "GiveawayBot",
        &["giveawaybot", "giveaway bot", "giveaway"],
    ),
    (
        "voicemaster",
        "VoiceMaster",
        &["voicemaster", "voice master"],
    ),
    ("tempvoice", "TempVoice", &["tempvoice", "temp voice"]),
    (
        "streamcord",
        "Streamcord",
        &["streamcord", "streamcord bot"],
    ),
    (
        "counting",
        "Counting",
        &["counting", "counting bot", "countr"],
    ),
    (
        "countingclassic",
        "Counting Classic",
        &["countingclassic", "counting classic"],
    ),
    ("mudae", "Mudae", &["mudae", "mudae bot"]),
    (
        "wouldyou",
        "Would You",
        &["would you", "wouldyou", "would you bot"],
    ),
    ("kotbo", "Kotbo", &["kotbo", "kotbo dev", "kotbo canary"]),
    ("staarbot", "StaaRBot", &["staarbot", "staar bot"]),
    ("minestaar", "MineStaaR", &["minestaar", "mine staar"]),
    ("staarcraft", "StaaRCraft", &["staarcraft", "staar craft"]),
    ("test-lsa", "Test LSA", &["test lsa", "testlsa"]),
];
