// The same shortcuts work in the interface and inside every website.
window.shortcut = (event) => {
  const mac = navigator.platform.startsWith('Mac')
  if (event.ctrlKey && event.key === 'Tab') return event.shiftKey ? 'previousTab' : 'nextTab'
  if (!(mac ? event.metaKey : event.ctrlKey) || event.shiftKey) return null
  const digit = /^Digit([1-9])$/.exec(event.code)?.[1]
  if (event.altKey) {
    if (digit && digit <= 4) return `panes${digit}`
    return { KeyS: 'toggleNames', KeyA: 'assistant', KeyM: 'mini' }[event.code] ?? null
  }
  if (digit) return `tab${digit}`
  return { t: 'newTab', w: 'closeTab', k: 'goTo', r: 'reload', ',': 'settings' }[event.key.toLowerCase()] ?? null
}
