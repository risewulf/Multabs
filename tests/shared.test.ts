import assert from 'node:assert/strict'
import { test } from 'node:test'
import { SITES, searchSites } from '../src/shared/catalog.ts'
import { GAP, paneRects, viewRect } from '../src/shared/geometry.ts'
import { bareTitle, normalizeUrl, plainUserAgent, unreadFromTitle } from '../src/shared/url.ts'

test('addresses people type become web addresses', () => {
  assert.equal(normalizeUrl(' example.com '), 'https://example.com/')
  assert.equal(normalizeUrl('localhost:3000/a'), 'http://localhost:3000/a')
  assert.equal(normalizeUrl('http://example.com'), 'http://example.com/')
  for (const bad of ['', 'hello', 'two words.com', 'javascript:alert(1)', 'file:///etc/passwd', 'https://user:pass@example.com']) {
    assert.equal(normalizeUrl(bad), null, bad)
  }
})

test('unread counts are read from page titles', () => {
  const cases: [string, number][] = [
    ['(3) Discord | #general', 3], ['(99+) X', 99], ['Inbox (12) - me@example.com - Gmail', 12], ['Inbox (1,204) - me@example.com', 1204],
    ['• Discord | Friends', 1], ['GitHub', 0], ['Report (2024) final', 0],
  ]
  for (const [title, count] of cases) assert.equal(unreadFromTitle(title), count, title)
  assert.equal(bareTitle('(3) Discord | #general'), 'Discord | #general')
  assert.equal(bareTitle('• Discord'), 'Discord')
})

test('the user agent keeps Chrome and loses Electron', () => {
  const ua = 'Mozilla/5.0 (X11) AppleWebKit/537.36 (KHTML, like Gecko) Multabs/0.1.0 Chrome/140.0 Electron/45.8.2 Safari/537.36'
  assert.equal(plainUserAgent(ua, 'Multabs'), 'Mozilla/5.0 (X11) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36')
})

test('panes fill the window without overlapping', () => {
  for (const count of [1, 2, 3, 4]) {
    const rects = paneRects(1281, 803, count, 0.4, true)
    assert.equal(rects.length, count)
    assert.equal(Math.max(...rects.map((r) => r.x + r.width)), 1281 - GAP)
    assert.equal(Math.max(...rects.map((r) => r.y + r.height)), 803 - GAP)
    rects.forEach((a, i) => rects.slice(i + 1).forEach((b) => {
      assert.ok(a.x + a.width + GAP <= b.x || b.x + b.width + GAP <= a.x || a.y + a.height + GAP <= b.y, `${count} panes overlap`)
    }))
  }
  assert.equal(viewRect({ x: 0, y: 0, width: 5, height: 5 }).height, 0)
})

test('every catalogue entry is usable', () => {
  assert.ok(SITES.length > 100)
  for (const site of SITES) {
    assert.ok(normalizeUrl(site.url), site.name)
    assert.match(site.color, /^#[0-9a-f]{6}$/i, site.name)
  }
})

test('search puts the closest name first and ignores accents and case', () => {
  assert.equal(searchSites('GIT', null)[0]?.id, 'github')
  assert.equal(searchSites('mail', null)[0]?.name.toLowerCase().includes('mail'), true)
  assert.deepEqual(searchSites('zzzz', null), [])
  assert.ok(searchSites('', 'dev').every((s) => s.category === 'dev'))
})
