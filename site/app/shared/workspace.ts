import { clampRatio } from './geometry.ts'
import type { Account, AppState, PaneCount, Tab, Workspace } from './types.ts'

export const emptyWorkspace = (): Workspace => ({
  accounts: [],
  tabs: [],
  panes: [null],
  focused: 0,
  ratio: 0.5,
})

/** Whether an account belongs to the space on screen. */
export const listed = ({ spaces, space }: Pick<AppState, 'spaces' | 'space'>, accountId: string): boolean =>
  !space || !!spaces.find((s) => s.id === space)?.accounts.includes(accountId)

/** Shows a tab: focuses the pane it is already in, otherwise puts it in the focused pane. */
export function showTab(ws: Workspace, tabId: string): Workspace {
  if (!ws.tabs.some((t) => t.id === tabId)) return ws
  const at = ws.panes.indexOf(tabId)
  if (at >= 0) return { ...ws, focused: at }
  return { ...ws, panes: ws.panes.map((p, i) => (i === ws.focused ? tabId : p)) }
}

export function addTab(ws: Workspace, tab: Tab, show = true): Workspace {
  const current = ws.tabs.findIndex((t) => t.id === ws.panes[ws.focused])
  const tabs = [...ws.tabs]
  tabs.splice(current < 0 ? tabs.length : current + 1, 0, tab)
  const next = { ...ws, tabs }
  return show ? showTab(next, tab.id) : next
}

/** Closes a tab and gives its pane to the nearest tab that is not on screen yet. */
export function closeTab(ws: Workspace, tabId: string): Workspace {
  const index = ws.tabs.findIndex((t) => t.id === tabId)
  if (index < 0) return ws
  const tabs = ws.tabs.filter((t) => t.id !== tabId)
  const hidden = tabs
    .map((t, i) => ({ id: t.id, distance: Math.abs(i - index + (i >= index ? 1 : 0)) }))
    .filter((t) => !ws.panes.includes(t.id))
    .sort((a, b) => a.distance - b.distance)
  const panes = ws.panes.map((p) => (p === tabId ? (hidden[0]?.id ?? null) : p))
  return { ...ws, tabs, panes }
}

export function moveTab(ws: Workspace, tabId: string, index: number): Workspace {
  const from = ws.tabs.findIndex((t) => t.id === tabId)
  if (from < 0) return ws
  const tabs = [...ws.tabs]
  const [tab] = tabs.splice(from, 1)
  tabs.splice(Math.min(tabs.length, Math.max(0, Math.trunc(index))), 0, tab!)
  return { ...ws, tabs }
}

export function setPaneCount(ws: Workspace, count: PaneCount): Workspace {
  if (count === ws.panes.length) return ws
  if (count > ws.panes.length) {
    const hidden = ws.tabs.map((t) => t.id).filter((id) => !ws.panes.includes(id))
    const extra = Array.from({ length: count - ws.panes.length }, () => hidden.shift() ?? null)
    return { ...ws, panes: [...ws.panes, ...extra] }
  }
  // Keep what the user is looking at, then the fullest of the remaining panes, in order.
  const keep = ws.panes
    .map((id, i) => ({ i, rank: i === ws.focused ? 0 : id ? 1 : 2 }))
    .sort((a, b) => a.rank - b.rank || a.i - b.i)
    .slice(0, count)
    .map((p) => p.i)
    .sort((a, b) => a - b)
  return { ...ws, panes: keep.map((i) => ws.panes[i]!), focused: keep.indexOf(ws.focused) }
}

export function removeAccount(ws: Workspace, accountId: string): Workspace {
  const closed = ws.tabs
    .filter((t) => t.accountId === accountId)
    .reduce((acc, tab) => closeTab(acc, tab.id), ws)
  return { ...closed, accounts: closed.accounts.filter((a) => a.id !== accountId) }
}

/** Repairs a workspace read from disk, so a damaged file can never block the app. */
export function reviveWorkspace(input: unknown): Workspace {
  const raw = (input ?? {}) as Partial<Workspace>
  const text = (v: unknown): v is string => typeof v === 'string' && v.length > 0
  const accounts = (Array.isArray(raw.accounts) ? raw.accounts : []).filter(
    (a): a is Account => !!a && text(a.id) && text(a.url) && text(a.name) && text(a.color),
  )
  const known = new Set(accounts.map((a) => a.id))
  const tabs = (Array.isArray(raw.tabs) ? raw.tabs : [])
    .filter((t): t is Tab => !!t && text(t.id) && text(t.url) && known.has(t.accountId))
    .map((t) => ({ ...t, title: text(t.title) ? t.title : '' }))
  const open = new Set(tabs.map((t) => t.id))
  const seen = new Set<string>()
  const panes = (Array.isArray(raw.panes) ? raw.panes : []).slice(0, 4).map((p) => {
    if (typeof p !== 'string' || !open.has(p) || seen.has(p)) return null
    seen.add(p)
    return p
  })
  if (panes.length === 0) panes.push(tabs[0]?.id ?? null)
  const focused = Number.isInteger(raw.focused) && raw.focused! >= 0 && raw.focused! < panes.length ? raw.focused! : 0
  return { accounts, tabs, panes, focused, ratio: clampRatio(raw.ratio ?? 0.5) }
}
