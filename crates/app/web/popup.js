// Linux does not say whether a page asks for a small window, as sign-in pages do, or for a new tab. The address says it instead.
;(() => {
  const { open } = window
  const asked = function (url, name, features) {
    const small = /\b(width|height|popup)\b/i.test(String(features ?? ''))
    let to
    try {
      to = small && (url ? new URL(url, document.baseURI).href : 'about:blank')
    } catch {}
    if (!to || to.includes('#')) return open.apply(window, arguments)
    return open.call(window, `${to}#multabs-popup`, name, features)
  }
  Object.defineProperty(asked, 'name', { value: 'open' })
  window.open = asked
})()
