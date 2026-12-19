// Runs in every website, before its own code. It tells Multabs the few things it needs to know.
;(() => {
  if (window !== window.top) return
  const bridge = window.__TAURI_INTERNALS__
  const tell = (message) => bridge?.invoke('site_message', { message }).catch(() => {})

  // Notifications: the website believes it talks to the browser, and Multabs shows them with the account's name.
  const shown = new Map()
  let count = 0
  class SiteNotification extends EventTarget {
    static permission = 'granted'
    static maxActions = 0
    static requestPermission(done) {
      done?.('granted')
      return Promise.resolve('granted')
    }
    onclick = null
    onshow = null
    onclose = null
    onerror = null
    constructor(title, options = {}) {
      super()
      const { body = '', tag = '', silent = false, icon = '', data = null } = options ?? {}
      Object.assign(this, { title: String(title), body: String(body), tag: String(tag), silent: !!silent, icon: String(icon), data })
      const id = (count = (count + 1) % 1e6)
      shown.set(id, this)
      if (shown.size > 50) shown.delete(shown.keys().next().value)
      tell({ kind: 'notify', id, title: this.title, body: this.body, tag: this.tag, silent: this.silent })
      setTimeout(() => this.#fire('show'))
    }
    close() {
      this.#fire('close')
    }
    #fire(type) {
      const event = new Event(type, { cancelable: true })
      this.dispatchEvent(event)
      this[`on${type}`]?.call(this, event)
    }
    static clicked(id) {
      shown.get(id)?.#fire('click')
    }
  }
  const clicked = SiteNotification.clicked
  delete SiteNotification.clicked
  Object.defineProperty(SiteNotification, 'name', { value: 'Notification' })
  Object.defineProperty(window, 'Notification', { value: SiteNotification, configurable: true, writable: true })
  Object.defineProperty(window, '__multabsClicked', { value: clicked })
  const worker = window.ServiceWorkerRegistration?.prototype
  if (worker) worker.showNotification = async (title, options) => void new SiteNotification(title, options)
  const query = navigator.permissions?.query?.bind(navigator.permissions)
  if (query) {
    navigator.permissions.query = async (wanted) => {
      if (wanted?.name !== 'notifications') return query(wanted)
      return Object.assign(new EventTarget(), { name: 'notifications', state: 'granted', onchange: null })
    }
  }

  // Where the page is. Many sites change address without loading a new page.
  let last = ''
  const place = () => {
    const { navigation } = window
    const message = { kind: 'place', url: location.href, back: navigation?.canGoBack ?? true, forward: navigation?.canGoForward ?? true }
    const now = JSON.stringify(message)
    if (now !== last && location.protocol.startsWith('http')) tell(message)
    last = now
  }
  window.navigation?.addEventListener('currententrychange', () => setTimeout(place))
  addEventListener('popstate', () => setTimeout(place))
  addEventListener('load', () => {
    place()
    const icon = document.querySelector('link[rel~="icon"]')?.href ?? new URL('/favicon.ico', location.href).href
    tell({ kind: 'icon', url: icon })
  })

  // Someone is there: the lock waits. Said once in a while, not at each move.
  let told = 0
  const touch = (event) => {
    if (!event.isTrusted || Date.now() - told < 20000) return
    told = Date.now()
    tell({ kind: 'touch' })
  }
  for (const type of ['pointerdown', 'pointermove', 'keydown', 'wheel']) addEventListener(type, touch, { capture: true, passive: true })

  addEventListener('focus', () => tell({ kind: 'focus' }))
  addEventListener('fullscreenchange', () => tell({ kind: 'fullscreen', on: !!document.fullscreenElement }), true)
  const shared = new Set(['favourite', 'history', 'downloads', 'address', 'find', 'zoomIn', 'zoomOut', 'zoomReset'])
  // Ctrl and the wheel change the size, unless the page uses them. Listening only while Ctrl is down keeps scrolling fast.
  let turned = 0
  const wheel = (event) => {
    if (event.defaultPrevented || !event.ctrlKey) return
    event.preventDefault()
    if (Date.now() - turned < 60 || !event.deltaY) return
    turned = Date.now()
    tell({ kind: 'key', name: event.deltaY < 0 ? 'zoomIn' : 'zoomOut' })
  }
  addEventListener('keydown', (event) => event.key === 'Control' && addEventListener('wheel', wheel, { passive: false }), true)
  addEventListener('keyup', (event) => event.key === 'Control' && removeEventListener('wheel', wheel), true)
  addEventListener('keydown', (event) => {
    const name = event.isTrusted && shortcut(event)
    if (!name) return
    // Documents, maps and editors have their own use for these, so the page goes first, as in a browser.
    if (shared.has(name)) return
    event.preventDefault()
    event.stopImmediatePropagation()
    tell({ kind: 'key', name })
  }, true)
  addEventListener('keydown', (event) => {
    const name = event.isTrusted && !event.defaultPrevented && shortcut(event)
    if (!name || !shared.has(name)) return
    event.preventDefault()
    tell({ kind: 'key', name })
  })
})()
