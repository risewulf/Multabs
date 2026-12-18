import {
  BrowserWindow, Menu, WebContentsView, app, clipboard, desktopCapturer, dialog, session, shell,
  type MenuItemConstructorOptions, type Session, type WebContents,
} from 'electron'
import { randomUUID } from 'node:crypto'
import type { App } from './app.ts'
import { VIEW_RADIUS, paneRects, viewRect } from '../shared/geometry.ts'
import { hostOf, isWebUrl, plainUserAgent, unreadFromTitle } from '../shared/url.ts'
import type { Account, TabStatus } from '../shared/types.ts'

type Live = { view: WebContentsView; accountId: string; error: string | null; hiddenSince: number }

const MAX_ICON_BYTES = 200_000
const ABORTED = -3
/** Harmless, and part of how the sites normally work. */
const ALWAYS_ALLOWED = new Set(['notifications', 'fullscreen', 'clipboard-sanitized-write', 'pointerLock', 'keyboardLock'])
const ASKED = { media: 'askMedia', geolocation: 'askGeolocation', 'clipboard-read': 'askClipboard' } as const

export const partitionOf = (accountId: string) => `persist:account-${accountId}`
export const asleep: TabStatus = {
  loading: false, canGoBack: false, canGoForward: false, unread: 0, audible: false, error: null, asleep: true,
}

/** Owns the website views: one per awake tab, each in the session of its account. */
export class Views {
  private live = new Map<string, Live>()
  private ready = new Set<string>()
  private asking = new Map<string, Promise<boolean>>()
  private app: App

  constructor(app: App) {
    this.app = app
    setInterval(() => this.sleepHidden(), 60_000).unref()
  }

  contents = (tabId: string | null | undefined) => (tabId ? this.live.get(tabId)?.view.webContents : undefined)

  status(tabId: string, title: string): TabStatus {
    const live = this.live.get(tabId)
    if (!live) return asleep
    const wc = live.view.webContents
    return {
      loading: wc.isLoadingMainFrame(),
      canGoBack: wc.navigationHistory.canGoBack(),
      canGoForward: wc.navigationHistory.canGoForward(),
      unread: unreadFromTitle(title),
      audible: wc.isCurrentlyAudible(),
      error: live.error,
      asleep: false,
    }
  }

  /** Makes the native views match the workspace: create, place, show, hide and destroy. */
  sync() {
    const { win, ws, settings, screen } = this.app
    const open = new Set(ws.tabs.map((t) => t.id))
    for (const id of [...this.live.keys()]) if (!open.has(id)) this.destroy(id)

    const [width = 0, height = 0] = win.getContentSize()
    const rects = paneRects(width, height, ws.panes.length, ws.ratio, settings.sidebarOpen)
    const shown = new Set<string>()
    if (screen === 'panes') {
      ws.panes.forEach((tabId, i) => {
        if (!tabId) return
        const live = this.live.get(tabId) ?? this.create(tabId)
        if (!live || live.error) return
        live.view.setBounds(this.app.fullscreenTab === tabId ? { x: 0, y: 0, width, height } : viewRect(rects[i]!))
        live.view.setBorderRadius(this.app.fullscreenTab === tabId ? 0 : VIEW_RADIUS)
        shown.add(tabId)
      })
    }
    for (const [id, live] of this.live) {
      const visible = shown.has(id) && (!this.app.fullscreenTab || this.app.fullscreenTab === id)
      if (visible) live.hiddenSince = 0
      else live.hiddenSince ||= Date.now()
      live.view.setVisible(visible)
    }
  }

  retry(tabId: string) {
    const live = this.live.get(tabId)
    if (!live) return
    live.error = null
    live.view.webContents.reload()
  }

  go(tabId: string, url: string) {
    const live = this.live.get(tabId)
    if (!live) return
    live.error = null
    void live.view.webContents.loadURL(url).catch(() => {})
  }

  applyMute(account: Account) {
    for (const live of this.live.values()) {
      if (live.accountId === account.id) live.view.webContents.setAudioMuted(!!account.muted)
    }
  }

  async forget(accountId: string) {
    const ses = session.fromPartition(partitionOf(accountId))
    await ses.clearStorageData()
    await ses.clearCache()
    await ses.clearAuthCache()
  }

  private create(tabId: string): Live | undefined {
    const tab = this.app.ws.tabs.find((t) => t.id === tabId)
    const account = this.app.account(tab?.accountId)
    if (!tab || !account) return
    this.prepareSession(account.id)
    const view = new WebContentsView({
      webPreferences: {
        partition: partitionOf(account.id),
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
        spellcheck: true,
      },
    })
    const live: Live = { view, accountId: account.id, error: null, hiddenSince: 0 }
    this.live.set(tabId, live)
    view.setBackgroundColor('#ffffff')
    this.app.win.contentView.addChildView(view)

    const wc = view.webContents
    wc.setAudioMuted(!!account.muted)
    this.guard(wc, account.id)

    const changed = () => this.app.publish()
    for (const event of ['did-start-loading', 'did-stop-loading', 'audio-state-changed'] as const) {
      wc.on(event as 'did-start-loading', changed)
    }
    wc.on('did-start-navigation', (details) => {
      if (details.isMainFrame && !details.isSameDocument && live.error) {
        live.error = null
        this.app.update()
      }
    })
    const remember = () => {
      const url = wc.getURL()
      if (isWebUrl(url)) this.app.patchTab(tabId, { url })
    }
    wc.on('did-navigate', remember)
    wc.on('did-navigate-in-page', (_e, _url, isMainFrame) => isMainFrame && remember())
    wc.on('page-title-updated', (_e, title) => this.app.patchTab(tabId, { title }))
    wc.on('page-favicon-updated', (_e, icons) => void this.keepIcon(account.id, wc.session, icons))
    wc.on('did-fail-load', (_e, code, description, _url, isMainFrame) => {
      if (!isMainFrame || code === ABORTED) return
      live.error = description || String(code)
      this.app.update()
    })
    wc.on('render-process-gone', (_e, details) => {
      if (details.reason === 'clean-exit') return
      live.error = details.reason
      this.app.update()
    })
    wc.on('focus', () => this.app.focusTab(tabId))
    wc.on('enter-html-full-screen', () => this.app.setFullscreenTab(tabId))
    wc.on('leave-html-full-screen', () => this.app.setFullscreenTab(null))
    void wc.loadURL(tab.url).catch(() => {})
    return live
  }

  private destroy(tabId: string) {
    const live = this.live.get(tabId)
    if (!live) return
    this.live.delete(tabId)
    if (this.app.fullscreenTab === tabId) this.app.setFullscreenTab(null)
    if (!this.app.win.isDestroyed()) this.app.win.contentView.removeChildView(live.view)
    live.view.webContents.close()
  }

  private sleepHidden() {
    const minutes = this.app.settings.sleepAfter
    if (!minutes) return
    let slept = false
    for (const [id, live] of this.live) {
      const idle = live.hiddenSince && Date.now() - live.hiddenSince > minutes * 60_000
      if (!idle || live.view.webContents.isCurrentlyAudible()) continue
      this.destroy(id)
      slept = true
    }
    if (slept) this.app.publish()
  }

  /** Rules every page of an account follows, popups included. */
  private guard(wc: WebContents, accountId: string) {
    wc.setWindowOpenHandler(({ url, disposition }) => {
      if (!isWebUrl(url) && url !== 'about:blank' && url !== '') {
        this.openOutside(url)
        return { action: 'deny' }
      }
      if (disposition !== 'new-window') {
        if (isWebUrl(url)) this.app.openUrl(accountId, url, disposition !== 'background-tab')
        return { action: 'deny' }
      }
      // Real popups are how "Sign in with Google" and the like work. They share the account's session.
      return {
        action: 'allow',
        overrideBrowserWindowOptions: {
          parent: this.app.win,
          autoHideMenuBar: true,
          webPreferences: {
            partition: partitionOf(accountId), sandbox: true, contextIsolation: true, nodeIntegration: false,
          },
        },
      }
    })
    wc.on('did-create-window', (child) => this.guard(child.webContents, accountId))
    wc.on('will-navigate', (event) => {
      if (isWebUrl(event.url) || event.url === 'about:blank') return
      event.preventDefault()
      this.openOutside(event.url)
    })
    wc.on('context-menu', (_e, params) => {
      const t = this.app.t
      const items: MenuItemConstructorOptions[] = []
      if (params.misspelledWord) {
        for (const word of params.dictionarySuggestions.slice(0, 5)) {
          items.push({ label: word, click: () => wc.replaceMisspelling(word) })
        }
        items.push({
          label: t('learnWord'),
          click: () => wc.session.addWordToSpellCheckerDictionary(params.misspelledWord),
        }, { type: 'separator' })
      }
      if (isWebUrl(params.linkURL)) {
        items.push(
          { label: t('openInNewTab'), click: () => this.app.openUrl(accountId, params.linkURL, true) },
          { label: t('openInBrowser'), click: () => void shell.openExternal(params.linkURL) },
          { label: t('copyLink'), click: () => clipboard.writeText(params.linkURL) },
          { type: 'separator' },
        )
      }
      if (params.mediaType === 'image' && isWebUrl(params.srcURL)) {
        items.push({ label: t('saveImage'), click: () => wc.downloadURL(params.srcURL) }, { type: 'separator' })
      }
      if (params.isEditable) items.push({ role: 'undo' }, { role: 'redo' }, { type: 'separator' }, { role: 'cut' })
      if (params.isEditable || params.selectionText) items.push({ role: 'copy' })
      if (params.isEditable) items.push({ role: 'paste' }, { role: 'selectAll' })
      if (!params.isEditable && !params.selectionText && !params.linkURL) {
        items.push(
          { label: t('back'), enabled: wc.navigationHistory.canGoBack(), click: () => wc.navigationHistory.goBack() },
          { label: t('reload'), click: () => wc.reload() },
        )
      }
      Menu.buildFromTemplate(items).popup({ window: BrowserWindow.fromWebContents(wc) ?? this.app.win })
    })
  }

  /** Mail and phone links go to the system. Every other scheme a page tries is ignored. */
  private openOutside(url: string) {
    if (/^(mailto|tel):/i.test(url)) void shell.openExternal(url)
  }

  private prepareSession(accountId: string) {
    if (this.ready.has(accountId)) return
    this.ready.add(accountId)
    const ses = session.fromPartition(partitionOf(accountId))
    ses.setUserAgent(plainUserAgent(ses.getUserAgent(), app.getName()))
    ses.setPermissionRequestHandler((_wc, permission, callback, details) => {
      void this.ask(accountId, permission, details.requestingUrl).then(callback, () => callback(false))
    })
    ses.setPermissionCheckHandler((_wc, permission, origin) => {
      if (ALWAYS_ALLOWED.has(permission)) return true
      return this.app.permissions[this.permissionKey(accountId, origin, permission)] === true
    })
    ses.setDisplayMediaRequestHandler((_request, callback) => void this.pickScreen(callback), { useSystemPicker: true })
  }

  private permissionKey(accountId: string, url: string, permission: string) {
    let origin = url
    try {
      origin = new URL(url).origin
    } catch {}
    return `${accountId} ${origin} ${permission}`
  }

  private async ask(accountId: string, permission: string, url: string): Promise<boolean> {
    if (ALWAYS_ALLOWED.has(permission)) return true
    if (!(permission in ASKED)) return false
    const key = this.permissionKey(accountId, url, permission)
    const known = this.app.permissions[key]
    if (known !== undefined) return known
    const pending = this.asking.get(key)
    if (pending) return pending
    const t = this.app.t
    const question = dialog
      .showMessageBox(this.app.win, {
        type: 'question',
        message: t(ASKED[permission as keyof typeof ASKED], { host: hostOf(url) }),
        detail: t('askDetail', { name: this.app.account(accountId)?.name ?? '' }),
        buttons: [t('allow'), t('deny')],
        defaultId: 1,
        cancelId: 1,
        noLink: true,
      })
      .then(({ response }) => {
        const allowed = response === 0
        this.app.permissions[key] = allowed
        this.app.saveSoon()
        return allowed
      })
      .finally(() => this.asking.delete(key))
    this.asking.set(key, question)
    return question
  }

  private async pickScreen(callback: (streams: Electron.Streams) => void) {
    const refuse = () => {
      // Electron reports a refused capture by throwing here; the page gets its normal error.
      try {
        callback({})
      } catch {}
    }
    const sources = await desktopCapturer.getSources({ types: ['screen', 'window'] }).catch(() => [])
    if (sources.length === 0) return refuse()
    let picked = false
    Menu.buildFromTemplate(
      sources.map((source) => ({
        label: source.name.slice(0, 60),
        click: () => {
          picked = true
          callback({ video: source })
        },
      })),
    ).popup({ window: this.app.win, callback: () => setTimeout(() => picked || refuse(), 200) })
  }

  private async keepIcon(accountId: string, ses: Session, icons: string[]) {
    if (this.app.account(accountId)?.siteId) return
    const url = icons.find(isWebUrl)
    if (!url) return
    try {
      const response = await ses.fetch(url)
      const type = response.headers.get('content-type')?.split(';')[0] ?? ''
      if (!response.ok || !type.startsWith('image/')) return
      const bytes = Buffer.from(await response.arrayBuffer())
      if (bytes.length > MAX_ICON_BYTES) return
      this.app.patchAccount(accountId, { icon: `data:${type};base64,${bytes.toString('base64')}` })
    } catch {
      // No icon is fine: the interface falls back to the first letter.
    }
  }
}

export const newId = () => randomUUID()
