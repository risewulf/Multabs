export type Account = {
  id: string
  /** Catalogue entry, or null for an address the user typed. */
  siteId: string | null
  url: string
  name: string
  color: string
  /** Favicon of the site as a data URL, once it has been seen. */
  icon?: string
  muted?: boolean
}

export type Tab = {
  id: string
  accountId: string
  url: string
  title: string
}

export type TabStatus = {
  loading: boolean
  canGoBack: boolean
  canGoForward: boolean
  unread: number
  audible: boolean
  error: string | null
  asleep: boolean
}

export type PaneCount = 1 | 2 | 3 | 4

export type Workspace = {
  accounts: Account[]
  tabs: Tab[]
  /** One entry per pane on screen: the tab it shows, or null. */
  panes: (string | null)[]
  focused: number
  /** Width share of the left pane when two are open. */
  ratio: number
}

export type Settings = {
  theme: 'system' | 'light' | 'dark'
  language: 'system' | 'en' | 'fr'
  /** Minutes before a hidden tab is unloaded. 0 keeps every tab awake. */
  sleepAfter: 0 | 15 | 60 | 240
  sidebarOpen: boolean
}

export type Screen = 'panes' | 'add' | 'edit' | 'settings'

export type Space = { id: string; name: string; color: string; accounts: string[] }

export type AppState = Workspace & {
  spaces: Space[]
  /** The space on screen, or null for all the accounts. */
  space: string | null
  settings: Settings
  status: Record<string, TabStatus>
  screen: Screen
  editing: string | null
  locale: 'en' | 'fr'
  platform: string
  fullscreen: boolean
  version: string
}

export type Command =
  | { type: 'account.add'; siteId: string | null; url: string; name: string; color: string }
  | { type: 'account.update'; id: string; name: string; color: string }
  | { type: 'account.open'; id: string }
  | { type: 'account.menu'; id: string }
  | { type: 'account.remove'; id: string }
  | { type: 'space.enter'; id: string | null }
  | { type: 'tab.open'; id: string }
  | { type: 'tab.close'; id: string }
  | { type: 'tab.move'; id: string; index: number }
  | { type: 'tab.menu'; id: string }
  | { type: 'tab.go'; id: string; url: string }
  | { type: 'tab.nav'; id: string; action: 'back' | 'forward' | 'reload' | 'stop' }
  | { type: 'pane.focus'; index: number }
  | { type: 'pane.count'; count: PaneCount }
  | { type: 'pane.ratio'; ratio: number }
  | { type: 'screen'; screen: Screen; accountId?: string }
  | { type: 'settings'; patch: Partial<Settings> }
  | { type: 'window'; action: 'close' | 'minimize' | 'zoom' }

export type Bridge = {
  getState: () => Promise<AppState>
  onState: (listener: (state: AppState) => void) => () => void
  send: (command: Command) => void
}
