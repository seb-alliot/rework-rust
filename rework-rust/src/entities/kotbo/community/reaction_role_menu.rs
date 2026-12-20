use runique::prelude::*;

model! {
    ReactionRoleMenu,
    table: "reaction_role_menus",
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        title: text [required],
        // List of { emoji?: string, label: string, roleId: string, mode?: "toggle" | "add_only", style?: "secondary" | "primary" | "success" | "danger" }
        options: json [required],
        // "toggle" | "add_only", surchargeable bouton par bouton, ou "exclusive" : un
        // seul rôle du menu à la fois, en prendre un retire les autres (couleurs...).
        button_mode: text [default: "toggle"],
        // Texte du message sous le titre ; vide, le bot explique ce que font les boutons.
        description: text [nullable],
        // Nombre de membres qui ont le rôle, affiché sur chaque bouton.
        show_counts: bool [default: false],
        // Couleur de la barre de l'embed (« #RRGGBB ») ; vide, le bleu Discord.
        embed_color: text [nullable],

        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id)],
    },
}
