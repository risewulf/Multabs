// The same shortcuts work in the interface and inside every website.
window.shortcut = (event) => {
  const mac = navigator.platform.startsWith('Mac')
  if (event.ctrlKey && event.key === 'Tab') return event.shiftKey ? 'previousTab' : 'nextTab'
  if (event.key === 'F5') return 'reload'
  if (!(mac ? event.metaKey : event.ctrlKey)) return null
  const digit = /^Digit([1-9])$/.exec(event.code)?.[1]
  // "+" needs Shift on many keyboards. On French ones "-" is also the 6, which goes to a tab.
  if (!event.altKey && !digit && ['+', '='].includes(event.key)) return 'zoomIn'
  if (!event.altKey && !digit && event.key === '-') return 'zoomOut'
  if (!event.altKey && !event.shiftKey && (event.code === 'Digit0' || event.code === 'Numpad0')) return 'zoomReset'
  if (event.shiftKey) {
    if (event.altKey) return null
    if (digit) return `space${digit}`
    return { t: 'reopen', l: 'lock', s: 'capture' }[event.key.toLowerCase()] ?? null
  }
  if (event.altKey) {
    if (digit && digit <= 4) return `panes${digit}`
    return { KeyS: 'toggleNames', KeyA: 'assistant', KeyM: 'mini', KeyT: 'translate' }[event.code] ?? null
  }
  if (digit) return `tab${digit}`
  const name = { t: 'newTab', w: 'closeTab', k: 'goTo', l: 'address', r: 'reload', d: 'favourite', h: 'history', j: 'downloads', ',': 'settings' }[event.key.toLowerCase()]
  // The engine of Windows has its own search in the page, better than ours.
  return name ?? (event.key.toLowerCase() === 'f' && !navigator.platform.startsWith('Win') ? 'find' : null)
}
