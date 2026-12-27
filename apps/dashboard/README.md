# Ressources du dashboard

Le dashboard est servi par le serveur Rust (`rework-rust/`). Ce dossier garde ce que ce serveur et le bot lisent encore :

- `public/` : icônes, images des cartes de rang, sons, manifeste et service worker, servis à la racine du site.
- `messages/` : textes français et anglais d'origine, dont viennent ceux de `rework-rust/locales/`.
- `src/lib/demo/generated/prismaDefaults.ts` : valeurs par défaut du schéma Prisma, lues par un test du bot.
- `scripts/` : génération des icônes du Studio, des valeurs Prisma et des sons.

`package.json` ne liste que les paquets nécessaires à ces scripts et à l'éditeur du site. Après une mise à jour de TipTap ou de Yjs :

```bash
bun run --filter @kotbo/dashboard build:editor
```
