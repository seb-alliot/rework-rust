import { existsSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig, type Plugin } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'
import { paraglideVitePlugin } from '@inlang/paraglide-js'
import { applyDemoHead } from './scripts/demo-head.mjs'

/** Titre, description et canonique de la démo publique (cf. scripts/demo-head.mjs). */
function demoHead(): Plugin {
  let isDemo = false
  return {
    name: 'kotbo-demo-head',
    configResolved(config) {
      isDemo = config.mode === 'demo'
    },
    transformIndexHtml(html) {
      return isDemo ? applyDemoHead(html) : html
    },
  }
}

/**
 * En dev, quand le serveur Rust sert le build (`vite build --watch`) : la page
 * se recharge d'elle-même après chaque build. Un fichier `/dev-reload.js` et
 * non un script en ligne, que la CSP refuserait. Absent du build de production.
 */
function reloadOnBuild(): Plugin {
  let watching = false
  return {
    name: 'kotbo-reload-on-build',
    configResolved(config) {
      watching = config.command === 'build' && Boolean(config.build.watch)
    },
    transformIndexHtml() {
      if (!watching) return
      return [{ tag: 'script', attrs: { src: '/dev-reload.js', defer: true }, injectTo: 'body' }]
    },
    generateBundle() {
      if (!watching) return
      this.emitFile({ type: 'asset', fileName: 'build-id.txt', source: String(Date.now()) })
      this.emitFile({ type: 'asset', fileName: 'dev-reload.js', source: DEV_RELOAD })
    },
  }
}

/** Demande l'identifiant du build chaque seconde ; recharge quand il change. */
const DEV_RELOAD = `(() => {
  let seen = null
  setInterval(async () => {
    try {
      const answer = await fetch('/build-id.txt', { cache: 'no-store' })
      if (!answer.ok) return
      const id = await answer.text()
      if (seen === null) seen = id
      // Laisse Vite finir d'écrire les autres fichiers du build.
      else if (id !== seen) setTimeout(() => location.reload(), 300)
    } catch {}
  }, 1000)
})()
`

const dashboardDir = dirname(fileURLToPath(import.meta.url))
const localEnvDir = resolve(dashboardDir, '.')
const rootEnvDir = resolve(dashboardDir, '../..')
const envDir = existsSync(resolve(localEnvDir, '.env')) ? localEnvDir : rootEnvDir

export default defineConfig({
  envDir,
  envPrefix: ['VITE_', 'DISCORD_'],
  plugins: [
    svelte({
      experimental: {
        disableSvelteResolveWarnings: true,
      },
    }),
    tailwindcss(),
    // Le Dockerfile compile paraglide dans une couche cachee, puis pose cette
    // variable. Garder la strategie ci-dessous alignee avec DockerfileDash.
    ...(process.env.KOTBO_SKIP_PARAGLIDE
      ? []
      : [
          paraglideVitePlugin({
            project: './project.inlang',
            outdir: './src/lib/paraglide',
            strategy: ['localStorage', 'preferredLanguage', 'baseLocale'],
            outputStructure: 'locale-modules',
          }),
        ]),
    demoHead(),
    reloadOnBuild(),
  ],
  server: {
    // Sites communautaires en développement : même relais que nginx en
    // production, l'API ne servant le site qu'à un dashboard connu.
    proxy: {
      '/s/': {
        target: process.env.VITE_API_URL || 'http://localhost:8787',
        changeOrigin: true,
        rewrite: (path) => `/api/site/render${path}`,
        headers: { 'X-Forwarded-Host': 'localhost:5173', 'X-Forwarded-Proto': 'http' },
      },
      '/robots.txt': {
        target: process.env.VITE_API_URL || 'http://localhost:8787',
        changeOrigin: true,
        rewrite: () => '/api/site/robots.txt',
      },
    },
  },
  optimizeDeps: {
    include: [
      'monaco-editor/esm/vs/editor/editor.api.js',
      'monaco-editor/esm/vs/editor/edcore.main.js',
    ],
  },
  worker: {
    format: 'es',
  },
  build: {
    // Le calcul de la taille gzip de chaque asset au build est purement
    // informatif et coute plusieurs secondes sur un projet de cette taille.
    reportCompressedSize: false,
    rollupOptions: {
      output: {
        manualChunks(id) {
          // Le registre n'importe désormais que les icônes réellement
          // utilisées. Garder Lucide dans un chunk stable permet à nginx de le
          // conserver un an entre deux déploiements du code applicatif.
          if (id.includes('node_modules/lucide-svelte')) {
            return 'vendor-icons'
          }
          return undefined
        },
      },
    },
  },
})
