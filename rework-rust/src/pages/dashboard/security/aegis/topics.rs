//! The topics AegisAI sorts the messages by.
use tools::writing::translated_texts::text;

/// The topics the bot knows, `aegis_topic_` before each giving its text.
const KNOWN: [&str; 30] = [
    "jeux_video",
    "jeux_societe_jdr",
    "pop_culture",
    "musique",
    "sport",
    "cuisine",
    "animaux",
    "voyage_lieux",
    "programmation",
    "pc_hardware",
    "ia_data",
    "reseau_selfhost",
    "cybersecurite",
    "art_dessin",
    "creation_audio",
    "video_streaming",
    "ecriture_fanfics",
    "vie_quotidienne",
    "travail_etudes",
    "sante_bienetre",
    "humour_memes",
    "actualite_societe",
    "politique_religion",
    "achats_argent",
    "nsfw_sexualite",
    "drogues_alcool",
    "serveur",
    "presentations_accueil",
    "bavardage",
    "autre",
];

/// The name of a topic; as the bot writes it for one without a text yet.
pub fn topic_label(topic: &str) -> String {
    if KNOWN.contains(&topic) {
        text(&format!("aegis_topic_{topic}"))
    } else {
        topic.replace('_', " ")
    }
}
