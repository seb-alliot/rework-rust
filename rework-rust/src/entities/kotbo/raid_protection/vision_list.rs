use runique::prelude::*;

// Catalogue Kotbo Vision personnalisé : un registre d'images interdites, propre au
// serveur. Une liste = un seul type de contenu, sinon les variantes rattachées
// faussent la détection.
model! {
    VisionList,
    table: "vision_lists",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        enabled: bool [default: true],
        // Salon où sont signalées les images proches mais non certaines.
        review_channel_id: text [nullable],
        // Sanction propre à la liste ; null = celle de Kotbo Vision.
        sanction: text [nullable],
        duration_min: int [nullable],
        created_by: text [nullable],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: ScamImageHash via list_id as images,
    },
    meta: {
        unique_together: [(guild_id, name)],
    },
}
