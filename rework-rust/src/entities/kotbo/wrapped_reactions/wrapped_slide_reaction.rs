use runique::prelude::*;

// Réaction d'un membre à une slide du Wrapped serveur. Une ligne par (serveur, slide, emoji, membre) : poser deux
// fois la même réaction ne crée rien. L'emoji appartient à une liste blanche fixe du contrat. Les compteurs sont
// agrégés à la lecture, l'auteur n'est jamais exposé. Supprimée avec le serveur, exportée et effacée avec le membre.
model! {
    WrappedSlideReaction,
    table: "wrapped_slide_reactions",
    pk: id => Pk,
    {
        guild_id: text [required],
        slide_id: text [required],
        emoji: text [required],
        user_id: text [required],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, slide_id, emoji, user_id)],
        indexes: [(user_id)],
    },
}
