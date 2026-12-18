import { BrowserWindow, Menu, app, dialog, ipcMain, nativeTheme, type MenuItemConstructorOptions } from 'electron'
import { join } from 'node:path'
import { Views, newId } from './views.ts'
import { reviveSettings, save, type Saved } from './store.ts'
import { siteById } from '../shared/catalog.ts'
import { clampRatio } from '../shared/geometry.ts'
import { translator, type Translate } from '../shared/i18n.ts'
import { hostOf, normalizeUrl } from '../shared/url.ts'
import { addTab, closeTab, moveTab, removeAccount, setPaneCount, showTab } from '../shared/workspace.ts'
import type { Account, AppState, Command, PaneCount, Screen, Settings, Tab, Workspace } from '../shared/types.ts'

const mac = process.platform === 'darwin'
const colorOk = (value: string) => /^#[0-9a-f]{6}$/i.test(value)
const cleanName = (value: string, fallback: string) => value.trim().slice(0, 60) || fallback

/** The window and everything in it. The state lives here; the interface only draws it. */
export class App {
  win: BrowserWindow
  ws: Workspace
  settings: Settings
  permissions: Record<string, boolean>
  screen: Screen = 'panes'
  editing: string | null = null
  fullscreenTab: string | null = null
  t: Translate = translator('en')
  private views: Views
  private saveTimer: NodeJS.Timeout | undefined
  private publishing = false

  constructor(saved: Saved) {
    this.ws = saved.workspace
    this.settings = saved.settings
    this.permissions = saved.permissions
    if (this.ws.accounts.length === 0) this.screen = 'add'
    nativeTheme.themeSource = this.settings.theme

    const { bounds } = saved
    this.win = new BrowserWindow({
      ...bounds,
      minWidth: 820,
      minHeight: 520,
      show: false,
      title: 'Multabs',
      backgroundColor: nativeTheme.shouldUseDarkColors ? '#0E1013' : '#E7E9EC',
      ...(mac
        ? { titleBarStyle: 'hidden' as const, trafficLightPosition: { x: 18, y: 17 } }
        : { frame: false }),
      webPreferences: {
        preload: join(import.meta.dirname, '../preload/index.cjs'),
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
      },
    })
    this.views = new Views(this)
    this.applyLocale()

    const ui = this.win.webContents
    ui.setWindowOpenHandler(() => ({ action: 'deny' }))
    ui.on('will-navigate', (event) => event.preventDefault())
    this.win.once('ready-to-show', () => {
      if (bounds.maximized) this.win.maximize()
      this.win.show()
    })
    const relayout = () => this.views.sync()
    for (const event of ['resize', 'maximize', 'unmaximize', 'enter-full-screen', 'leave-full-screen'] as const) {
      this.win.on(event as 'resize', relayout)
    }
    this.win.on('enter-full-screen', () => this.publish())
    this.win.on('leave-full-screen', () => this.publish())
    this.win.on('resized', () => this.saveSoon())
    this.win.on('moved', () => this.saveSoon())
    this.win.on('close', () => this.saveNow())
    // Windows is shutting down or signing out: there is no time to wait, only to start writing.
    this.win.on('session-end', () => void this.flush())

    ipcMain.handle('state', (event) => (event.sender === ui ? this.state() : null))
    ipcMain.on('command', (event, command: Command) => {
      if (event.sender === ui) this.run(command)
    })

    const dev = process.env['ELECTRON_RENDERER_URL']
    if (dev && !app.isPackaged) void this.win.loadURL(dev)
    else void this.win.loadFile(join(import.meta.dirname, '../renderer/index.html'))
    this.views.sync()
  }

  flush = () => this.views.flush()
  account = (id: string | null | undefined) => this.ws.accounts.find((a) => a.id === id)

  state(): AppState {
    const { accounts, tabs, panes, focused, ratio } = this.ws
    return {
      accounts, tabs, panes, focused, ratio,
      settings: this.settings,
      status: Object.fromEntries(tabs.map((tab) => [tab.id, this.views.status(tab.id, tab.title)])),
      screen: this.screen,
      editing: this.editing,
      locale: this.locale(),
      platform: process.platform,
      fullscreen: this.win.isFullScreen(),
      version: app.getVersion(),
    }
  }

  /** Sends the state to the interface, at most once per turn of the event loop. */
  publish() {
    if (this.publishing) return
    this.publishing = true
    setImmediate(() => {
      this.publishing = false
      if (this.win.isDestroyed()) return
      const state = this.state()
      this.win.webContents.send('state', state)
      app.setBadgeCount(Object.values(state.status).reduce((sum, s) => sum + s.unread, 0))
    })
  }

  /** Call after any change to the workspace. */
  update() {
    this.views.sync()
    this.publish()
    this.saveSoon()
  }

  patchTab(id: string, patch: Partial<Tab>) {
    this.ws = { ...this.ws, tabs: this.ws.tabs.map((t) => (t.id === id ? { ...t, ...patch } : t)) }
    this.publish()
    this.saveSoon()
  }

  patchAccount(id: string, patch: Partial<Account>) {
    this.ws = { ...this.ws, accounts: this.ws.accounts.map((a) => (a.id === id ? { ...a, ...patch } : a)) }
    this.publish()
    this.saveSoon()
  }

  openUrl(accountId: string, url: string, show: boolean) {
    this.ws = addTab(this.ws, { id: newId(), accountId, url, title: '' }, show)
    this.update()
  }

  focusTab(tabId: string) {
    const index = this.ws.panes.indexOf(tabId)
    if (index < 0 || index === this.ws.focused) return
    this.ws = { ...this.ws, focused: index }
    this.publish()
    this.saveSoon()
  }

  setFullscreenTab(tabId: string | null) {
    this.fullscreenTab = tabId
    this.win.setFullScreen(!!tabId)
    this.views.sync()
  }

  run(command: Command) {
    switch (command.type) {
      case 'account.add': {
        const site = command.siteId ? siteById.get(command.siteId) : undefined
        const url = site?.url ?? normalizeUrl(command.url)
        if (!url || !colorOk(command.color)) return
        const account: Account = {
          id: newId(),
          siteId: site?.id ?? null,
          url,
          name: cleanName(command.name, site?.name ?? hostOf(url)),
          color: command.color,
        }
        this.ws = { ...this.ws, accounts: [...this.ws.accounts, account] }
        this.screen = 'panes'
        return this.openUrl(account.id, url, true)
      }
      case 'account.update': {
        const account = this.account(command.id)
        if (!account || !colorOk(command.color)) return
        this.patchAccount(account.id, { name: cleanName(command.name, account.name), color: command.color })
        return this.show('panes')
      }
      case 'account.open': {
        const account = this.account(command.id)
        if (!account) return
        const { tabs, panes, focused } = this.ws
        const mine = tabs.filter((t) => t.accountId === account.id)
        this.screen = 'panes'
        if (mine.length === 0) return this.openUrl(account.id, account.url, true)
        // Clicking an account that is already in front goes through its tabs.
        const current = mine.findIndex((t) => t.id === panes[focused])
        const next = current >= 0 ? mine[(current + 1) % mine.length]! : (mine.find((t) => panes.includes(t.id)) ?? mine[0]!)
        return this.openTab(next.id)
      }
      case 'account.menu':
        return this.accountMenu(command.id)
      case 'account.remove':
        return void this.confirmRemove(command.id)
      case 'tab.open':
        return this.openTab(command.id)
      case 'tab.close':
        this.ws = closeTab(this.ws, command.id)
        return this.update()
      case 'tab.move':
        this.ws = moveTab(this.ws, command.id, command.index)
        return this.update()
      case 'tab.menu': {
        const tab = this.ws.tabs.find((t) => t.id === command.id)
        return tab && this.accountMenu(tab.accountId, tab.id)
      }
      case 'tab.go': {
        const url = normalizeUrl(command.url)
        if (url) this.views.go(command.id, url)
        return this.update()
      }
      case 'tab.nav': {
        const wc = this.views.contents(command.id)
        if (!wc) return
        if (command.action === 'back') wc.navigationHistory.goBack()
        else if (command.action === 'forward') wc.navigationHistory.goForward()
        else if (command.action === 'stop') wc.stop()
        else this.views.retry(command.id)
        return this.update()
      }
      case 'pane.focus': {
        if (this.ws.panes[command.index] === undefined) return
        this.ws = { ...this.ws, focused: command.index }
        this.views.contents(this.ws.panes[command.index])?.focus()
        return this.update()
      }
      case 'pane.count':
        if (![1, 2, 3, 4].includes(command.count)) return
        this.ws = setPaneCount(this.ws, command.count)
        return this.show('panes')
      case 'pane.ratio':
        this.ws = { ...this.ws, ratio: clampRatio(command.ratio) }
        return this.update()
      case 'screen':
        return this.show(command.screen, command.accountId)
      case 'settings':
        this.settings = reviveSettings(command.patch, this.settings)
        nativeTheme.themeSource = this.settings.theme
        this.applyLocale()
        return this.update()
      case 'window':
        if (command.action === 'close') this.win.close()
        else if (command.action === 'minimize') this.win.minimize()
        else if (this.win.isMaximized()) this.win.unmaximize()
        else this.win.maximize()
    }
  }

  private openTab(id: string) {
    this.ws = showTab(this.ws, id)
    this.show('panes')
    this.views.contents(id)?.focus()
  }

  private show(screen: Screen, accountId?: string) {
    // With no account there is nothing behind the catalogue to go back to.
    this.screen = screen === 'panes' && this.ws.accounts.length === 0 ? 'add' : screen
    this.editing = screen === 'edit' ? (accountId ?? null) : null
    this.update()
    if (this.screen !== 'panes') this.win.webContents.focus()
  }

  private accountMenu(accountId: string, tabId?: string) {
    const account = this.account(accountId)
    if (!account) return
    const items: MenuItemConstructorOptions[] = [
      { label: this.t('newTab'), click: () => { this.screen = 'panes'; this.openUrl(accountId, account.url, true) } },
      {
        label: this.t(account.muted ? 'unmute' : 'mute'),
        click: () => {
          this.patchAccount(accountId, { muted: !account.muted })
          this.views.applyMute(this.account(accountId)!)
        },
      },
      { label: this.t('editAccount'), click: () => this.show('edit', accountId) },
      { type: 'separator' },
      ...(tabId ? [{ label: this.t('closeTab'), click: () => this.run({ type: 'tab.close', id: tabId }) }] : []),
      { label: this.t('remove'), click: () => void this.confirmRemove(accountId) },
    ]
    Menu.buildFromTemplate(items).popup({ window: this.win })
  }

  private async confirmRemove(accountId: string) {
    const account = this.account(accountId)
    if (!account) return
    const { response } = await dialog.showMessageBox(this.win, {
      type: 'warning',
      message: this.t('removeTitle', { name: account.name }),
      detail: this.t('removeText', { site: siteById.get(account.siteId ?? '')?.name ?? hostOf(account.url) }),
      buttons: [this.t('removeConfirm'), this.t('cancel')],
      defaultId: 1,
      cancelId: 1,
      noLink: true,
    })
    if (response !== 0) return
    this.ws = removeAccount(this.ws, accountId)
    for (const key of Object.keys(this.permissions)) if (key.startsWith(`${accountId} `)) delete this.permissions[key]
    this.show('panes')
    await this.views.forget(accountId)
  }

  private locale(): 'en' | 'fr' {
    const { language } = this.settings
    if (language !== 'system') return language
    return app.getLocale().startsWith('fr') ? 'fr' : 'en'
  }

  private applyLocale() {
    this.t = translator(this.locale())
    const t = this.t
    const focusedTab = () => this.ws.panes[this.ws.focused]
    const step = (by: number) => {
      const { tabs } = this.ws
      if (tabs.length === 0) return
      const at = tabs.findIndex((tab) => tab.id === focusedTab())
      this.openTab(tabs[(at + by + tabs.length) % tabs.length]!.id)
    }
    const nav = (action: 'back' | 'forward' | 'reload') => () => {
      const id = focusedTab()
      if (id) this.run({ type: 'tab.nav', id, action })
    }
    const template: MenuItemConstructorOptions[] = [
      ...(mac ? [{ role: 'appMenu' as const }] : []),
      {
        label: t('menuFile'),
        submenu: [
          { label: t('addAccount'), accelerator: 'CmdOrCtrl+T', click: () => this.show('add') },
          {
            label: t('closeTab'), accelerator: 'CmdOrCtrl+W',
            click: () => {
              const id = focusedTab()
              if (this.screen !== 'panes') this.show('panes')
              else if (id) this.run({ type: 'tab.close', id })
            },
          },
          { type: 'separator' },
          { label: t('settings'), accelerator: 'CmdOrCtrl+,', click: () => this.show('settings') },
          ...(mac ? [] : [{ type: 'separator' as const }, { role: 'quit' as const }]),
        ],
      },
      { label: t('menuEdit'), role: 'editMenu' },
      {
        label: t('menuView'),
        submenu: [
          { label: t('reload'), accelerator: 'CmdOrCtrl+R', click: nav('reload') },
          { label: t('back'), accelerator: mac ? 'Cmd+[' : 'Alt+Left', click: nav('back') },
          { label: t('forward'), accelerator: mac ? 'Cmd+]' : 'Alt+Right', click: nav('forward') },
          { type: 'separator' },
          ...([1, 2, 3, 4] as PaneCount[]).map((count) => ({
            label: t(`panes${count}` as 'panes1'),
            accelerator: `CmdOrCtrl+Alt+${count}`,
            click: () => this.run({ type: 'pane.count', count }),
          })),
          { type: 'separator' },
          {
            label: t('toggleSidebar'), accelerator: 'CmdOrCtrl+Alt+S',
            click: () => this.run({ type: 'settings', patch: { sidebarOpen: !this.settings.sidebarOpen } }),
          },
        ],
      },
      {
        label: t('menuTabs'),
        submenu: [
          { label: t('nextTab'), accelerator: 'Ctrl+Tab', click: () => step(1) },
          { label: t('previousTab'), accelerator: 'Ctrl+Shift+Tab', click: () => step(-1) },
          { type: 'separator' },
          ...Array.from({ length: 9 }, (_, i) => ({
            label: `${t('tabs')} ${i + 1}`,
            accelerator: `CmdOrCtrl+${i + 1}`,
            click: () => {
              const tab = this.ws.tabs[i]
              if (tab) this.openTab(tab.id)
            },
          })),
        ],
      },
      { label: t('menuWindow'), role: 'windowMenu' },
    ]
    Menu.setApplicationMenu(Menu.buildFromTemplate(template))
  }

  saveSoon() {
    clearTimeout(this.saveTimer)
    this.saveTimer = setTimeout(() => this.saveNow(), 400)
  }

  saveNow() {
    clearTimeout(this.saveTimer)
    if (this.win.isDestroyed()) return
    save({
      workspace: this.ws,
      settings: this.settings,
      permissions: this.permissions,
      bounds: { ...this.win.getNormalBounds(), maximized: this.win.isMaximized() },
    })
  }
}
