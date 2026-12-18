// Writes crates/core/src/catalog.json, read by the app and the website, from catalog-source.json and the simple-icons package.
// Run it with `npm run catalog` after editing the source list.
import { readFileSync, writeFileSync } from 'node:fs'
import * as icons from 'simple-icons'

const source = JSON.parse(readFileSync(new URL('./catalog-source.json', import.meta.url), 'utf8'))
const bySlug = new Map(Object.values(icons).filter((i) => i?.slug).map((i) => [i.slug, i]))
const sites = []
const lettered = []
for (const [category, entries] of Object.entries(source)) {
  for (const [id, name, url, slug, color] of entries) {
    const icon = bySlug.get(slug)
    if (!icon) lettered.push(name)
    if (!icon && !color) throw new Error(`${name}: no icon, so it needs a colour`)
    sites.push({ id, name, url, category, color: color ?? `#${icon.hex}`, ...(icon && { path: icon.path }) })
  }
}
const ids = new Set(sites.map((s) => s.id))
if (ids.size !== sites.length) throw new Error('Duplicate site id')
writeFileSync(new URL('../crates/core/src/catalog.json', import.meta.url), JSON.stringify(sites, null, 1) + '\n')
console.log(`${sites.length} sites, ${lettered.length} without a logo: ${lettered.join(', ')}`)
