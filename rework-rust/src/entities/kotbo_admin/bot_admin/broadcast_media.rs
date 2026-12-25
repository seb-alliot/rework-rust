use runique::prelude::*;

// Image hebergee par Kotbo pour les broadcasts.
// Discord refuse les URL `data:` et fait expirer ses propres liens CDN signes
// (`?ex=&is=&hm=`) : une image uploadee doit donc etre servie par une URL
// publique stable, sinon l'embed affiche "Echec du chargement de l'image".
model! {
    BroadcastMedia,
    table: "broadcast_media",
    columns: camelCase,
    pk: id => Pk,
    {
        // Jeton secret present dans l'URL publique : le media reste non listable
        // sans authentification, mais Discord peut le telecharger librement.
        token: text [required, unique],
        file_name: text [required],
        mime_type: text [required],
        size: int [required],
        data: blob [required],
        uploaded_by: text [required],
        usage_count: int [default: 0],

        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (uploaded_by) as "broadcast_media_uploadedBy_idx",
        ],
    },
}
