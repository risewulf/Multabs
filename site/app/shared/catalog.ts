import data from '../../../crates/core/src/catalog.json' with { type: 'json' }
import type { TextKey } from './i18n.ts'

export type Site = { id: string; name: string; url: string; category: Category; color: string; path?: string }
export const CATEGORIES = [
  'social', 'messaging', 'mail', 'dev', 'ai', 'work', 'video', 'music', 'games', 'shops',
] as const satisfies readonly TextKey[]
export type Category = (typeof CATEGORIES)[number]

export const SITES = data as Site[]
export const siteById = new Map(SITES.map((s) => [s.id, s]))

const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** Name matches first (start of the name, then start of a word, then anywhere), then the address. */
export function searchSites(query: string, category: Category | null): Site[] {
  const pool = category ? SITES.filter((s) => s.category === category) : SITES
  const q = plain(query.trim())
  if (!q) return pool
  return pool
    .map((site) => {
      const name = plain(site.name)
      const rank = name.startsWith(q) ? 0 : name.includes(` ${q}`) ? 1 : name.includes(q) ? 2 : site.url.includes(q) ? 3 : 9
      return { site, rank }
    })
    .filter((r) => r.rank < 9)
    .sort((a, b) => a.rank - b.rank)
    .map((r) => r.site)
}

export const ACCOUNT_COLORS = ['#FF5C38', '#F2B01E', '#3DBE7B', '#22B8C7', '#4C8DFF', '#F0649B', '#9BC53D', '#8E99A8'] as const
