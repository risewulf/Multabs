// Runs in the page in front when the user asks for its translation. It gives the texts of the page, those on
// screen first, and leaves `put` and `undo` behind to change them in place. Only text is ever written.
(() => {
  const SKIP = 'script, style, noscript, code, pre, textarea, input, select, svg, math, [contenteditable=""], [contenteditable="true"], [translate="no"], .notranslate'
  const LIMIT = 80000
  const before = window.__multabsTranslation
  const known = new Set(before?.nodes.filter((node, i) => node.data === before.now[i]))
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode(node) {
      const parent = node.parentElement
      if (!parent || known.has(node) || !/\p{L}{2}/u.test(node.data) || parent.closest(SKIP)) return NodeFilter.FILTER_REJECT
      return (parent.checkVisibility?.() ?? true) ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT
    },
  })
  const all = []
  while (walker.nextNode()) all.push(walker.currentNode)
  const range = document.createRange()
  const onScreen = (node) => {
    range.selectNodeContents(node)
    const { bottom, top } = range.getBoundingClientRect()
    return bottom > 0 && top < innerHeight
  }
  const seen = new Map(all.map((node) => [node, onScreen(node)]))
  const ordered = [...all.filter((node) => seen.get(node)), ...all.filter((node) => !seen.get(node))]
  const nodes = []
  let size = 0
  for (const node of ordered) if ((size += node.data.length) <= LIMIT) nodes.push(node)
  const was = nodes.map((node) => node.data)
  const now = [...was]
  const page = { nodes, now,
    put(texts) {
      for (const [index, text] of Object.entries(texts)) {
        const node = nodes[index]
        // The page may have changed this text in the meantime.
        if (!node || node.data !== was[index] || typeof text !== 'string') continue
        const [, start, end] = /^(\s*)[^]*?(\s*)$/.exec(was[index])
        node.data = now[index] = start + text.trim() + end
      }
    },
    undo() {
      nodes.forEach((node, i) => { if (node.data === now[i]) node.data = was[i] })
      before?.undo()
      delete window.__multabsTranslation
    },
  }
  Object.defineProperty(window, '__multabsTranslation', { configurable: true, value: page })
  return was.map((text) => text.trim().replace(/\s+/g, ' '))
})()
