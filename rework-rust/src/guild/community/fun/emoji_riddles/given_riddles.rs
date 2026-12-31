//! The riddles the bot brings, drawn with those of the staff.
use runique::translation::Lang;

/// The emojis, the answers in French, and those in English when they differ. The bot
/// keeps the same list.
type Given = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const GIVEN: [Given; 34] = [
    (
        "🦁👑",
        &["le roi lion", "roi lion"],
        &["the lion king", "lion king"],
    ),
    ("🕷️👨", &["spider-man", "spiderman"], &[]),
    (
        "🧊👸❄️",
        &["la reine des neiges", "reine des neiges"],
        &["frozen"],
    ),
    ("🦇👨", &["batman"], &[]),
    (
        "🍫🏭",
        &["charlie et la chocolaterie"],
        &["charlie and the chocolate factory"],
    ),
    (
        "👽📞🏠",
        &["e.t.", "et l'extraterrestre"],
        &["e.t.", "et the extra terrestrial"],
    ),
    (
        "🧙‍♂️💍",
        &["le seigneur des anneaux", "seigneur des anneaux"],
        &["the lord of the rings", "lord of the rings"],
    ),
    ("🐉🎂", &["shrek"], &[]),
    ("🚢🧊💔", &["titanic"], &[]),
    ("👨‍🚀🌾🥔", &["seul sur mars"], &["the martian"]),
    (
        "🐟🔍",
        &["le monde de nemo", "nemo"],
        &["finding nemo", "nemo"],
    ),
    ("🦖🏝️", &["jurassic park"], &[]),
    ("🐀👨‍🍳🇫🇷", &["ratatouille"], &[]),
    ("🤠🚀🧸", &["toy story"], &[]),
    ("🏠🎈👴", &["là-haut"], &["up"]),
    (
        "👻🚫🔫",
        &["sos fantômes", "ghostbusters"],
        &["ghostbusters"],
    ),
    ("⚡👓🧙‍♂️", &["harry potter"], &[]),
    ("🦈🏖️😱", &["les dents de la mer"], &["jaws"]),
    ("🐼🥋", &["kung fu panda"], &[]),
    (
        "🏴‍☠️🚢🌴",
        &["pirates des caraïbes"],
        &["pirates of the caribbean"],
    ),
    ("🧞‍♂️🪔🐒", &["aladdin", "aladin"], &[]),
    ("👠🎃🕛", &["cendrillon"], &["cinderella"]),
    (
        "🍎😴👸",
        &["blanche-neige", "blanche neige et les sept nains"],
        &["snow white", "snow white and the seven dwarfs"],
    ),
    ("🤥👃🪵", &["pinocchio"], &[]),
    (
        "🌹👹👸",
        &["la belle et la bête", "belle et la bête"],
        &["beauty and the beast"],
    ),
    (
        "🧜‍♀️🌊",
        &["la petite sirène", "petite sirène"],
        &["the little mermaid", "little mermaid"],
    ),
    ("🚗⚡🏁", &["cars"], &[]),
    ("🧔🔨⚡", &["thor"], &[]),
    ("🦍🏙️✈️", &["king kong"], &[]),
    (
        "🐺👧🧺",
        &["le petit chaperon rouge", "petit chaperon rouge"],
        &["little red riding hood"],
    ),
    (
        "🐷🐷🐷🐺",
        &["les trois petits cochons", "trois petits cochons"],
        &["the three little pigs", "three little pigs"],
    ),
    (
        "🐰⏰🎩",
        &["alice au pays des merveilles"],
        &["alice in wonderland"],
    ),
    (
        "🌧️🐱🐶",
        &["il pleut des cordes", "pleuvoir des cordes"],
        &["raining cats and dogs", "it's raining cats and dogs"],
    ),
    ("⏰💰", &["le temps c'est de l'argent"], &["time is money"]),
];

/// Those riddles. The answers of both languages are taken, those of `lang` come first:
/// the first one is shown to the players.
pub fn given(lang: Lang) -> impl Iterator<Item = (&'static str, Vec<&'static str>)> {
    let is_french = lang.code() == "fr";
    GIVEN.iter().map(move |(emojis, french, english)| {
        let (first, then) = if is_french {
            (french, english)
        } else {
            (english, french)
        };
        let mut answers = first.to_vec();
        answers.extend(then.iter().filter(|answer| !first.contains(answer)));
        (*emojis, answers)
    })
}
