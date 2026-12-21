use runique::prelude::*;

// Personnalisation de la carte `/rank`, volontairement hors de toute guilde :
// elle appartient à l'utilisateur et le suit sur tous les serveurs, alors que
// le niveau et l'XP affichés dessus restent propres à chaque serveur.
model! {
    RankCardPreference,
    table: "rank_card_preferences",
    columns: camelCase,
    pk: user_id => Pk,
    {
        background_id: text [default: "default"],
        font_id: text [default: "default"],
        emojis: json_binary [default: "[]"],
        frame_id: text [default: "classic"],
        pattern_id: text [default: "none"],
        bar_style_id: text [default: "solid"],
        title_id: text [nullable],
        badges: json_binary [default: "[]"],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
}
