import { siteById } from '../../src/shared/catalog.ts'
import { clampRatio } from '../../src/shared/geometry.ts'
import { hostOf, normalizeUrl } from '../../src/shared/url.ts'
import { addTab, closeTab, moveTab, setPaneCount, showTab } from '../../src/shared/workspace.ts'
import type { Account, AppState, Bridge, Command, TabStatus } from '../../src/shared/types.ts'

const awake: TabStatus = { loading: false, canGoBack: false, canGoForward: false, unread: 0, audible: false, error: null, asleep: false }

/** Stands in for the desktop app's main process: same commands, same state, no websites. */
export function demoBridge(locale: 'fr' | 'en', compact: boolean): Bridge {
  const [personal, work] = locale === 'fr' ? ['Perso', 'Boulot'] : ['Personal', 'Work']
  let next = 0
  const id = () => `d${next++}`
  const account = (siteId: string, name: string, color: string): Account => ({
    id: id(), siteId, url: siteById.get(siteId)!.url, name, color,
  })
  const accounts = [
    account('discord', personal!, '#FF5C38'),
    account('discord', 'Gaming', '#3DBE7B'),
    account('gmail', work!, '#4C8DFF'),
    account('github', personal!, '#FF5C38'),
    account('github', work!, '#4C8DFF'),
  ]
  const title: Record<string, string> = { discord: 'Discord', github: 'GitHub', gmail: 'Gmail' }
  const tabs = accounts.map((a) => ({ id: id(), accountId: a.id, url: a.url, title: title[a.siteId!]! }))
  const unread: Record<string, number> = { [tabs[1]!.id]: 3, [tabs[2]!.id]: 2 }

  let state: AppState = {
    accounts, tabs,
    panes: compact ? [tabs[0]!.id] : [tabs[0]!.id, tabs[1]!.id],
    focused: 0, ratio: 0.5,
    settings: { theme: 'light', language: locale, sleepAfter: 0, sidebarOpen: !compact },
    status: {}, screen: 'panes', editing: null, locale, platform: 'web', fullscreen: false, version: '0.1.0',
  }
  const listeners = new Set<(state: AppState) => void>()
  const set = (patch: Partial<AppState>) => {
    state = { ...state, ...patch }
    for (const tabId of state.panes) if (tabId) delete unread[tabId]
    state.status = Object.fromEntries(state.tabs.map((t) => [t.id, { ...awake, unread: unread[t.id] ?? 0 }]))
    listeners.forEach((listener) => listener(state))
  }
  set({})
  if (!compact) unread[tabs[1]!.id] = 3

  const run = (command: Command) => {
    switch (command.type) {
      case 'account.add': {
        const site = siteById.get(command.siteId ?? '')
        const url = site?.url ?? normalizeUrl(command.url)
        if (!url) return
        const added: Account = { id: id(), siteId: site?.id ?? null, url, name: command.name, color: command.color }
        const ws = addTab({ ...state, accounts: [...state.accounts, added] }, { id: id(), accountId: added.id, url, title: site?.name ?? hostOf(url) })
        return set({ ...ws, screen: 'panes' })
      }
      case 'account.update':
        return set({
          accounts: state.accounts.map((a) => (a.id === command.id ? { ...a, name: command.name, color: command.color } : a)),
          screen: 'panes', editing: null,
        })
      case 'account.open': {
        const tab = state.tabs.find((t) => t.accountId === command.id)
        if (tab) return set({ ...showTab(state, tab.id), screen: 'panes' })
        const target = state.accounts.find((a) => a.id === command.id)!
        return set({ ...addTab(state, { id: id(), accountId: target.id, url: target.url, title: hostOf(target.url) }), screen: 'panes' })
      }
      case 'tab.menu': {
        const tab = state.tabs.find((t) => t.id === command.id)
        return set({ screen: 'edit', editing: tab?.accountId ?? null })
      }
      case 'account.menu': return set({ screen: 'edit', editing: command.id })
      case 'tab.open': return set({ ...showTab(state, command.id), screen: 'panes' })
      case 'tab.close': return set(closeTab(state, command.id))
      case 'tab.move': return set(moveTab(state, command.id, command.index))
      case 'pane.focus': return set({ focused: command.index })
      case 'pane.count': return set({ ...setPaneCount(state, command.count), screen: 'panes' })
      case 'pane.ratio': return set({ ratio: clampRatio(command.ratio) })
      case 'screen': return set({ screen: command.screen, editing: command.accountId ?? null })
      case 'settings': {
        const settings = { ...state.settings, ...command.patch }
        document.documentElement.style.colorScheme = settings.theme === 'system' ? 'light dark' : settings.theme
        return set({ settings, locale: settings.language === 'system' ? locale : settings.language })
      }
    }
  }

  return {
    getState: async () => state,
    onState: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    send: run,
  }
}
