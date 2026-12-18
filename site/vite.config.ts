import { defineConfig, type Plugin } from 'vite'
import react from '@vitejs/plugin-react'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { CATEGORIES, SITES } from '../src/shared/catalog.ts'
import { words } from './src/words.ts'

const here = import.meta.dirname
/** Where the site lives on its domain. Override it with SITE_BASE=/ to host it at the root. */
const base = process.env['SITE_BASE'] ?? '/multabs/'
const origin = process.env['SITE_ORIGIN'] ?? 'https://risewulf.xyz'
const escape = (text: string) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;')

/** Fills page.html with the words of each language, so both pages are plain static HTML. */
const pages: Plugin = {
  name: 'multabs-pages',
  configureServer(server) {
    server.watcher.add(resolve(here, 'page.html'))
  },
  transformIndexHtml: {
    order: 'pre',
    handler(html, ctx) {
      if (!html.includes('<!--page-->')) return html
      const lang = /\/en\/(index\.html)?$/.test(ctx.path) ? 'en' : 'fr'
      const w = words[lang]
      const blocks: Record<string, string> = {
        features: w.features.map((group) => `<div class="group"><h3>${escape(group.name)}</h3><ul>${
          group.items.map(([name, note]) => `<li tabindex="0" data-note="${escape(note).replace(/"/g, '&quot;')}">${escape(name)}</li>`).join('')
        }</ul><p class="sum">${escape(group.sum)}</p></div>`).join(''),
        list: w.list.map(([category, name]) => {
          const sites = SITES.filter((s) => s.category === category)
          return `<li><span>${escape(name)}</span><small>${sites.slice(0, 4).map((s) => escape(s.name)).join(', ')} ${escape(w.andMore.replace('{n}', String(sites.length - 4)))}</small></li>`
        }).join(''),
        faq: w.faq.map(([q, a]) => `<div class="pair"><h3>${escape(q)}</h3><p>${escape(a)}</p></div>`).join(''),
        tabs: w.plates.map((p, i) => `<button type="button" aria-pressed="${i === 0}">${escape(p.tab)}</button>`).join(''),
        plates: w.plates.map((p, i) => `<figure${i === 0 ? ' class="on"' : ''}><img src="${p.image}" width="1400" height="1400" alt="${escape(p.alt)}"${i ? ' loading="lazy"' : ''}></figure>`).join(''),
      }
      const body = readFileSync(resolve(here, 'page.html'), 'utf8').replace(/\{\{(\w+)\}\}/g, (_all, key: string) => {
        if (key in blocks) return blocks[key]!
        if (key === 'count') return String(SITES.length)
        if (key === 'base') return base
        if (key === 'categories') return String(CATEGORIES.length)
        const value = w.text[key as keyof typeof w.text]
        if (value === undefined) throw new Error(`No words for {{${key}}}`)
        if (key === 'home' || key === 'otherHref') return base + value
        return escape(value).replace('{count}', String(SITES.length))
      })
      return html.replace('<!--page-->', body)
        .replaceAll('%origin%', origin).replaceAll('%base%', base).replaceAll('%title%', escape(w.text.title)).replaceAll('%description%', escape(w.text.description))
    },
  },
}

export default defineConfig({
  root: here,
  base,
  plugins: [react(), pages],
  build: {
    outDir: resolve(here, '../dist/site'),
    emptyOutDir: true,
    // Keeps light-dark() as written, so the demo can switch theme by itself.
    cssTarget: ['chrome123', 'edge123', 'firefox120', 'safari17.5'],
    rollupOptions: { input: ['index.html', 'en/index.html', 'demo/index.html'].map((p) => resolve(here, p)) },
  },
})
