use runique::prelude::*;

// Identifiant persistant et unique par installation (une ligne par base de
// donnees). Sert d'empreinte machine pour les instances self-host : stocke
// en base plutot que dans un fichier local pour survivre aux redeploiements
// Docker sans configuration supplementaire (le Postgres d'un self-host doit
// deja persister pour que le bot fonctionne).
model! {
    LocalInstanceIdentity,
    table: "local_instance_identity",
    columns: camelCase,
    // Toujours "singleton" (defaut Prisma) : l'application le fournit a la creation.
    pk: id => Pk,
    {
        // UUID généré par l'application à la création.
        machine_fingerprint: text [required, unique],
        // Dernier bail signe par le master (voir instanceRegistry.ts) : conserve
        // pour qu'un redemarrage pendant une panne du master ne coupe pas une
        // instance autorisee.
        lease: text [nullable],
        created_at: timestamp [auto_now],
    },
}
