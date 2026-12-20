// The interface is HTML written by the Rust side (src/ui). This file only puts it on screen and sends
// back what the user does: `data-do` on a click, `data-menu` on a right click, `data-on-input` on typing.
const root = document.getElementById('app')
const send = (command) => window.__TAURI_INTERNALS__.invoke('command', { command })
const parse = (element, name) => JSON.parse(element.dataset[name])

/** Turns the current page into the new one, keeping the elements that did not change, focus included. */
function morph(from, to) {
  const was = from.getAttribute('value')
  for (const { name } of [...from.attributes]) if (!to.hasAttribute(name)) from.removeAttribute(name)
  for (const { name, value } of to.attributes) if (from.getAttribute(name) !== value) from.setAttribute(name, value)
  if (from.matches('input:not([type=radio]), textarea')) {
    // What the user typed stays, unless the value itself has a new one.
    const now = to.getAttribute('value')
    if (from !== document.activeElement && was !== now) from.value = now ?? ''
    return
  }
  const old = new Map([...from.children].filter((c) => c.id).map((c) => [c.id, c]))
  let at = from.firstChild
  for (const next of [...to.childNodes]) {
    const kept = next.id && old.get(next.id)
    if (kept && kept !== at) from.insertBefore(kept, at)
    const here = kept || at
    const same = here && here.nodeType === next.nodeType && here.nodeName === next.nodeName && (here.id || '') === (next.id || '')
    if (!same) {
      from.insertBefore(next, at)
      continue
    }
    if (here.nodeType === Node.ELEMENT_NODE) morph(here, next)
    else if (here.data !== next.data) here.data = next.data
    at = here.nextSibling
  }
  while (at) {
    const gone = at
    at = at.nextSibling
    gone.remove()
  }
}

let held = null
window.render = (html, language, theme) => {
  document.documentElement.lang = language
  document.documentElement.style.colorScheme = theme
  if (held?.moving) return (held.later = [html, language, theme])
  const next = document.createElement('div')
  next.id = 'app'
  next.innerHTML = html
  const chat = document.querySelector('.messages')
  const atEnd = !chat || chat.scrollHeight - chat.scrollTop - chat.clientHeight < 60
  const before = document.querySelector('[data-autofocus]')
  morph(root, next)
  const focus = document.querySelector('[data-autofocus]')
  if (focus && focus !== before) focus.focus({ preventScroll: true }), focus.select?.()
  if (atEnd) document.querySelector('.messages')?.scrollTo(0, 1e9)
}

const fields = (form) => Object.fromEntries([...new FormData(form)].map(([name, value]) => [name, String(value)]))

addEventListener('click', (event) => {
  const element = event.target.closest('[data-do]')
  if (element && !element.disabled) send(parse(element, 'do'))
})
addEventListener('submit', (event) => {
  event.preventDefault()
  send({ ...parse(event.target, 'form'), fields: fields(event.target) })
  if ('clear' in event.target.dataset) event.target.reset()
})
addEventListener('input', (event) => {
  const form = event.target.closest('[data-on-input]')
  if (form) send({ ...parse(form, 'onInput'), fields: fields(form) })
})
// Choices that count as soon as they are made: a time, a colour, a model.
addEventListener('change', (event) => {
  const form = event.target.closest('[data-on-change]')
  if (form) send({ ...parse(form, 'onChange'), fields: fields(form) })
})
addEventListener('contextmenu', (event) => {
  if (event.target.closest('input, textarea, .answer')) return
  event.preventDefault()
  const element = event.target.closest('[data-menu]')
  if (element) send(parse(element, 'menu'))
})
addEventListener('auxclick', (event) => {
  const tab = event.target.closest('.tab')
  if (event.button === 1 && tab) send({ do: 'closeTab', tab: tab.dataset.tab })
})

// Address fields select their text, and give up on Escape or when left.
addEventListener('focusin', (event) => event.target.matches('.address input') && event.target.select())
addEventListener('focusout', (event) => {
  if (!event.target.matches('.address input') || event.target.name === 'text') return
  // The arrows go from the address to the list under it, and back.
  if (event.relatedTarget?.closest('.suggestions')) return
  event.target.value = event.target.getAttribute('value') ?? ''
  send({ do: 'stopSuggesting' })
})
// A click on a suggestion must not first take the focus from the address, which would close the list.
addEventListener('mousedown', (event) => event.target.closest('.suggestions') && event.preventDefault())

// Someone is there: the lock waits.
let told = Date.now()
for (const type of ['pointermove', 'keydown', 'wheel']) addEventListener(type, () => {
  if (Date.now() - told < 20000) return
  told = Date.now()
  send({ do: 'touch' })
}, { passive: true })

// Keys for the whole computer: pressed here once, then read by the app. Letters by what is written on them.
addEventListener('keydown', (event) => {
  const { target, key, code } = event
  if (!target.matches?.('[data-keys]') || key === 'Tab') return
  event.preventDefault()
  event.stopImmediatePropagation()
  if (key === 'Escape') return target.blur()
  const last = /^[a-z]$/i.test(key) ? key.toUpperCase() : /^(Digit|Numpad)(\d)$/.exec(code)?.[2] ?? (/^F\d+$|^(Space|Home|End|Insert|PageUp|PageDown)$/.test(code) ? code : null)
  if (!last) return
  const held = [event.ctrlKey && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super'].filter(Boolean)
  send({ ...parse(target.form, 'onChange'), fields: { keys: [...held, last].join('+') } })
}, true)

addEventListener('keydown', (event) => {
  const { target, key } = event
  if (key === 'Escape') {
    if (target.matches('.address input:not([name=text])')) return target.blur()
    return send({ do: 'key', name: 'escape' })
  }
  if (key === 'Enter' && !event.shiftKey && target.matches('textarea')) {
    event.preventDefault()
    return target.form.requestSubmit()
  }
  if ((key === 'Enter' || key === ' ') && target.matches('.tab')) return target.click()
  if ((key === 'ArrowDown' || key === 'ArrowUp') && document.querySelector('.results')) {
    const list = [...document.querySelectorAll('.results button')]
    const index = list.indexOf(document.activeElement) + (key === 'ArrowDown' ? 1 : -1)
    event.preventDefault()
    const field = document.querySelector('.suggestions') ? '.pane:has(.suggestions) .address input' : '[data-autofocus]'
    return (list[index] ?? document.querySelector(field))?.focus()
  }
  if (target.matches('.divider')) {
    const step = { ArrowLeft: -0.05, ArrowRight: 0.05 }[key]
    if (step) send({ do: 'ratio', ratio: Number(target.dataset.ratio) + step })
  }
  const name = window.shortcut(event)
  if (name) event.preventDefault(), send({ do: 'key', name })
})

// Dragging: tabs change places, the divider changes the width of the panes. Both follow the pointer.
addEventListener('pointerdown', (event) => {
  if (event.button !== 0) return
  const tab = event.target.closest('.tab')
  if (tab && !event.target.closest('button')) {
    const tabs = [...tab.parentElement.children]
    const pitch = tabs.length > 1 ? tabs[1].offsetLeft - tabs[0].offsetLeft : tab.offsetWidth
    held = { tab, tabs, pitch, from: tabs.indexOf(tab), x: event.clientX }
    tab.setPointerCapture(event.pointerId)
    return
  }
  const divider = event.target.closest('.divider')
  if (divider) {
    held = { divider, grab: event.clientX - divider.offsetLeft, left: Number(divider.dataset.left), width: Number(divider.dataset.width) }
    divider.setPointerCapture(event.pointerId)
  }
})
let frame = 0
addEventListener('pointermove', (event) => {
  if (!held) return
  if (held.divider) {
    const ratio = (event.clientX - held.grab - held.left) / held.width
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(() => send({ do: 'ratio', ratio }))
    return
  }
  const { tabs, from, pitch } = held
  const raw = event.clientX - held.x
  if (!held.moving && Math.abs(raw) < 6) return
  held.moving = true
  const offset = Math.min((tabs.length - 1 - from) * pitch, Math.max(-from * pitch, raw))
  held.to = from + Math.round(offset / pitch)
  tabs.forEach((tab, i) => {
    const shift = i > from && i <= held.to ? -pitch : i < from && i >= held.to ? pitch : 0
    tab.style.transform = `translateX(${i === from ? offset : shift}px)`
    tab.classList.toggle('held', i === from)
  })
  held.tab.parentElement.classList.add('dragging')
})
const release = () => {
  const was = held
  held = null
  if (!was?.moving) return
  was.tabs.forEach((tab) => (tab.style.transform = '') || tab.classList.remove('held'))
  was.tab.parentElement.classList.remove('dragging')
  if (was.to !== was.from) send({ do: 'moveTab', tab: was.tab.dataset.tab, index: was.to })
  else if (was.later) window.render(...was.later)
}
addEventListener('pointerup', release)
addEventListener('pointercancel', release)
addEventListener('dblclick', (event) => event.target.closest('.divider') && send({ do: 'ratio', ratio: 0.5 }))

send({ do: 'ready' })
