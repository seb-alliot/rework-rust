use runique::prelude::*;

// Page de présentation ouverte par le menu (bouton ou menu déroulant)
model! {
    WelcomeMenuPage,
    table: "welcome_menu_pages",
    pk: id => Pk,
    {
        guild_id: text [required],
        order: int [default: 0],
        label: text [required],
        emoji: text [nullable],
        // Sous-texte affiché dans le menu déroulant
        summary: text [nullable],

        // Action déclenchée au clic : "EMBED" (défaut, affiche une page) | "ROLE" | "LINK"
        action_type: text [default: "EMBED"],
        // Pour actionType = "ROLE"
        role_id: text [nullable],
        // "ADD" | "REMOVE" | "TOGGLE" | "EXCLUSIVE"
        role_action: text [default: "ADD"],
        // Groupe mutuellement exclusif pour roleAction = "EXCLUSIVE"
        role_group: text [nullable],
        // Pour actionType = "LINK" (salon du serveur ou URL externe)
        link_url: text [nullable],

        // Utilisés uniquement pour actionType = "EMBED"
        embed_title: text [nullable],
        embed_description: text [nullable],
        embed_color: text [default: "#5865F2"],
        embed_image_url: text [nullable],
        embed_thumbnail_url: text [nullable],

        config_id: Pk [required],
    },
    relations: {
        belongs_to: WelcomeThreadConfig via config_id [cascade],
    },
    meta: {
        indexes: [(guild_id, order)],
    },
}
