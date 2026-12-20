// Uses a built app like a person would: the lock, the spaces, the extensions, the size of pages and their translation.
// node tests/features.mjs <path to the app> [--expect]   (Windows only)
import { spawn, spawnSync } from 'node:child_process'
import { createHash, generateKeyPairSync } from 'node:crypto'
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { deflateSync, crc32 } from 'node:zlib'

const [app, expect] = process.argv.slice(2)
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const shell = spawn('powershell', ['-NoProfile', '-File', join(import.meta.dirname, 'hands.ps1')], { stdio: ['pipe', 'pipe', 'inherit'] })
const answers = createInterface({ input: shell.stdout })[Symbol.asyncIterator]()
const hand = async (...words) => {
  shell.stdin.write(`${words.join('|')}\n`)
  return (await answers.next()).value
}
const pictures = resolve('pictures')
mkdirSync(pictures, { recursive: true })
let failed = 0

// A site that says what happens on it, and a model that "translates" by putting its answer in capitals.
const said = []
const site = createServer((request, response) => {
  const url = new URL(request.url, 'http://localhost')
  response.setHeader('access-control-allow-origin', '*')
  if (url.pathname === '/say') return said.push(url.searchParams.get('what')), response.end()
  if (url.pathname === '/login') {
    response.setHeader('content-type', 'text/html')
    return response.end(`<title>Login</title><style>html { background: #c81e1e }</style><form action="/home" method="post"><input name="email" autocomplete="username"><input type="password" name="password" autocomplete="current-password"><button>Go</button></form><script>
      const say = (what) => fetch('/say?what=' + encodeURIComponent(what))
      say('login'); document.forms[0].email.focus()
      const filled = setInterval(() => { if (document.querySelector('[type=password]:autofill')) say('filled'), clearInterval(filled) }, 200)</script>`)
  }
  if (url.pathname === '/chat') {
    response.setHeader('content-type', 'text/html')
    return response.end(`<title>Chat</title><style>html { background: #c81e1e }</style><textarea style="position:fixed;bottom:20px;left:20px;width:300px;height:60px"></textarea><script>
      const say = (what) => fetch('/say?what=' + encodeURIComponent(what))
      document.querySelector('textarea').oninput = (event) => say('field:' + event.target.value)
      const note = new Notification('Kero', { body: 'Are you there?' }); note.onclick = () => say('opened')</script>`)
  }
  if (url.pathname === '/favicon.ico') return response.writeHead(404).end()
  said.push(`visit:${url.pathname}`)
  response.setHeader('content-type', 'text/html')
  response.end(`<title>${url.pathname}</title><style>html { background: ${url.pathname === '/work' ? '#1e78c8' : '#c81e1e'}; height: 100% }</style><p>bread and butter</p><script>
    const say = (what) => fetch('/say?what=' + encodeURIComponent(what))
    onkeydown = (event) => say('key:' + event.key)
    onresize = () => say('width:' + innerWidth + ':' + devicePixelRatio)
    setInterval(() => { const text = document.querySelector('p').textContent; if (text !== window.last) say('text:' + (window.last = text)) }, 200)
  </script>`)
})
const model = createServer((request, response) => {
  let body = ''
  request.on('data', (part) => (body += part)).on('end', () => {
    if (!body) return response.end('{"data":[{"id":"test"}]}')
    const texts = JSON.parse(JSON.parse(body).messages[1].content)
    const answer = JSON.stringify(Object.fromEntries(Object.entries(texts).map(([number, text]) => [number, text.toUpperCase()])))
    response.end(`data: ${JSON.stringify({ choices: [{ delta: { content: answer } }] })}\n\ndata: [DONE]\n\n`)
  })
})
await Promise.all([new Promise((done) => site.listen(0, done)), new Promise((done) => model.listen(11434, '127.0.0.1', done))])
const home = `http://localhost:${site.address().port}`

/** An extension of our own, named as the store would name it: by its key. */
function extension(data) {
  const key = generateKeyPairSync('rsa', { modulusLength: 2048 }).publicKey.export({ type: 'spki', format: 'der' })
  const id = [...createHash('sha256').update(key).digest('hex').slice(0, 32)].map((digit) => String.fromCharCode(97 + parseInt(digit, 16))).join('')
  const folder = join(data, 'extensions', id)
  mkdirSync(folder, { recursive: true })
  const files = {
    'manifest.json': JSON.stringify({
      manifest_version: 3, name: 'Green', version: '1.0', key: key.toString('base64'), permissions: ['tabs'], host_permissions: ['<all_urls>'],
      action: { default_popup: 'popup.html' }, content_scripts: [{ matches: ['<all_urls>'], js: ['page.js'] }],
    }),
    'page.js': `document.documentElement.style.background = '#1ea03c'`,
    'popup.html': '<meta charset="utf-8"><body style="background:#102030;color:#fff">Green<script src="popup.js"></script>',
    'popup.js': `chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => fetch('${home}/say?what=' + encodeURIComponent('front:' + tabs[0]?.url)))`,
  }
  for (const [name, text] of Object.entries(files)) writeFileSync(join(folder, name), text)
}

/** A picture of one colour. */
function picture([r, g, b]) {
  const part = (name, data) => {
    const body = Buffer.concat([Buffer.from(name), data])
    const size = Buffer.alloc(4), sum = Buffer.alloc(4)
    size.writeUInt32BE(data.length), sum.writeUInt32BE(crc32(body))
    return Buffer.concat([size, body, sum])
  }
  const head = Buffer.from([0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0, 0, 0])
  const rows = Buffer.concat(Array(8).fill(Buffer.from([0, ...Array(8).fill([r, g, b]).flat()])))
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), part('IHDR', head), part('IDAT', deflateSync(rows)), part('IEND', Buffer.alloc(0))])
}

async function scene(name, { settings = {}, workspace = {}, prepare, ...rest }, play) {
  const data = join(tmpdir(), `multabs-features-${process.pid}-${name}`)
  mkdirSync(data, { recursive: true })
  const account = (id, path) => ({ id, siteId: null, url: home + path, name: id, color: '#FF5C38' })
  const tab = (id, accountId, path) => ({ id, accountId, url: path && home + path, title: '' })
  writeFileSync(join(data, 'multabs.json'), JSON.stringify({
    settings: { theme: 'dark', language: 'en', lookForUpdates: false, blockAds: false, provider: 'ollama', ...settings },
    workspace: {
      accounts: [{ id: 'browser', url: '', name: 'Browser', color: '#8E99A8' }, account('home', '/home'), account('work', '/work')],
      tabs: [tab('t0', 'home', '/home'), tab('t1', 'work', '/work')], panes: ['t0'], focused: 0, ratio: 0.5, ...workspace,
    }, ...rest,
  }))
  prepare?.(data)
  said.length = 0
  const child = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data }, stdio: ['ignore', 'ignore', process.env.MULTABS_LOG ? 'inherit' : 'ignore'] })
  for (let i = 0; i < 100 && (await hand('window', child.pid)) === 'none'; i++) await wait(200)
  const until = async (good, time = 25_000) => {
    for (const end = Date.now() + time; Date.now() < end; await wait(150)) if (await good()) return true
    return false
  }
  const test = async (what, good, time) => {
    const passed = await until(good, time)
    if (!passed) failed++
    console.log(`${passed ? 'ok   ' : 'BAD  '} ${name}: ${what}`)
    if (!passed) await hand('picture', join(pictures, `${name}-${failed}.png`)), console.log('      heard:', said.slice(-8).join(' '))
  }
  const see = (color) => async () => (await hand('pixel')) === color
  const heard = (what) => () => said.some((s) => s.startsWith(what))
  /** Letters to type, or keys to press together, as in "ctrl+l". */
  const keys = async (...all) => { for (const key of all) await hand(/^\w+\+|^(enter|escape|back|tab)$/.test(key) ? 'press' : 'type', key), await wait(400) }
  const [width] = (await hand('size')).split('x').map(Number)
  const saved = () => JSON.parse(readFileSync(join(data, 'multabs.json'), 'utf8'))
  const windows = async () => Number(await hand('count', child.pid))
  const shot = (what) => hand('picture', join(pictures, `${name}-${what}.png`))
  try {
    await play({ test, see, heard, keys, width, saved, windows, shot, data, until, pid: child.pid })
  } catch (error) {
    failed++
    console.log(`BAD   ${name}: ${error.message}`)
  }
  spawnSync('taskkill', ['/F', '/T', '/PID', String(child.pid)])
  await wait(800)
  rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 })
}

const RED = '#c81e1e', BLUE = '#1e78c8', GREEN = '#1ea03c'
// The fingerprint of 2468.
const code = { print: '$argon2id$v=19$m=19456,t=2,p=1$mKtlgHILIWTgyeKfZ+VFag$RT/lrVNMma7TP/3hkTHZusVgez+Q5tYK/gh7d7RJAqc' }

await scene('lock', { code }, async ({ test, see, heard, keys, shot, saved }) => {
  await test('it opens locked', async () => (await hand('pixel')) === '#1a1d22')
  await wait(1500)
  await test('no page was opened', () => !heard('visit')(), 300)
  await keys('1111', 'enter')
  await test('a wrong code is counted', () => saved().code.tries === 1, 5000)
  await shot('wrong')
  await keys('2468', 'enter')
  await test('the code opens it', see(RED))
  await hand('click', 600, 300)
  await keys('a')
  await test('the page has the keyboard', heard('key:a'), 5000)
  await keys('ctrl+shift+l')
  await test('a shortcut locks it', async () => !(await see(RED)()), 5000)
  await wait(500)
  said.length = 0
  await keys('bc', 'ctrl+t', 'ctrl+k')
  await test('nothing typed reaches the page', () => !heard('key:')(), 300)
  await keys('back', 'back', 'back', '2468', 'enter')
  await test('it opens again', see(RED), 8000)
})

await scene('spaces', { workspace: { spaces: [{ id: 's', name: 'Work', color: '#4C8DFF', accounts: ['work'] }] } }, async ({ test, see, keys, shot, saved }) => {
  await test('every account first', see(RED), 40_000)
  await keys('ctrl+shift+2')
  await test('a space shows its own page', see(BLUE))
  await shot('work')
  await keys('ctrl+w')
  await test('and nothing else once it is closed', () => saved().workspace.tabs.length === 1 && saved().workspace.panes[0] === null, 5000)
  await keys('ctrl+shift+t')
  await test('a closed tab opens again', see(BLUE))
  await keys('ctrl+shift+1')
  await test('the others are as they were', see(RED))
})

await scene('pages', {}, async ({ test, see, heard, keys, shot, saved }) => {
  await test('the page', see(RED), 40_000)
  await hand('click', 600, 300)
  await keys('ctrl+plus', 'ctrl+plus')
  await test('it gets larger', () => said.some((s) => /^width:\d+:1\.25/.test(s)), 8000)
  await test('its size is kept', () => saved().library.zoom?.localhost === 125, 5000)
  await keys('ctrl+0')
  await test('it is normal again', () => /:1$/.test(said.filter((s) => s.startsWith('width')).at(-1) ?? ''), 8000)
  await keys('ctrl+alt+t')
  await test('it is translated in place', heard('text:BREAD AND BUTTER'), 10_000)
  said.length = 0
  await keys('ctrl+alt+t')
  await test('the original comes back', heard('text:bread and butter'), 8000)
  await keys('ctrl+l', 'bre')
  await test('the address bar suggests', async () => !(await see(RED)()), 5000)
  await shot('suggestions')
  await keys('escape')
  await test('and gives the page back', see(RED), 8000)
  await hand('click', 600, 300)
  await keys('ctrl+f')
  await wait(1200)
  await shot('find')
})

await scene('extensions', { prepare: extension }, async ({ test, see, heard, width, windows, shot }) => {
  await test('it changes the page', see(GREEN), 40_000)
  const before = await windows()
  await hand('click', width - 8 - 14 - 28 * 4, 65)
  await test('its button opens a window', async () => (await windows()) > before, 10_000)
  await test('which knows the page in front', heard(`front:${home}/home`), 10_000)
  await wait(800)
  await shot('window')
})

await scene('picture', { settings: { backdrop: 'own' }, workspace: { panes: [null], tabs: [] }, prepare: (data) => writeFileSync(join(data, 'backdrop'), picture([200, 30, 200])) }, async ({ test, shot }) => {
  await test("the user's picture is behind", async () => (await hand('pixel', 300, 620)) === '#c81ec8', 20_000)
  await shot('backdrop')
})

await scene('shortcut', { settings: { shortcut: 'Ctrl+Shift+Space' } }, async ({ test, see, keys, windows, pid }) => {
  await test('the page', see(RED), 40_000)
  const front = async () => Number(await hand('front')) === pid
  const before = await windows()
  await keys('ctrl+shift+space')
  await test('the keys hide the window', async () => (await windows()) < before && !(await front()), 5000)
  const other = spawn('notepad.exe')
  await test('another app is in front', async () => !(await front()), 8000)
  await wait(1500)
  await keys('ctrl+shift+space')
  await test('they bring it back above the other app', async () => (await front()) && (await see(RED)()), 8000)
  other.kill()
})

await scene('passwords', { workspace: { tabs: [{ id: 't0', accountId: 'home', url: `${home}/login`, title: '' }] } }, async ({ test, heard, keys, width, shot }) => {
  await test('the page', heard('login'), 40_000)
  await wait(1000)
  await hand('click', 320, 100)
  await keys('me', 'tab', 'Correct-Horse-42', 'enter')
  await test('it signs in', heard('visit:/home'), 8000)
  await wait(3000)
  await shot('asked')
  // "Save", in the small window of the engine.
  await hand('click', width - 8 - 157, 84 + 257)
  await wait(1500)
  said.length = 0
  await keys('ctrl+l', `${home}/login`, 'enter')
  await test('the sign-in page again', heard('login'), 10_000)
  await wait(800)
  await hand('click', 600, 300)
  await test('the password is filled in', heard('filled'), 8000)
  await shot('filled')
})

await scene('capture', {}, async ({ test, see, keys, data, shot }) => {
  await test('the page', see(RED), 40_000)
  await hand('click', 600, 300)
  await keys('ctrl+shift+s')
  const taken = () => { try { return readFileSync(join(data, 'capture')).subarray(1, 4).toString() === 'PNG' } catch { return false } }
  await test('a picture is taken', taken, 10_000)
  await wait(700)
  await shot('picture')
  await keys('escape')
  await test('it is gone afterwards', () => !taken(), 5000)
})

await scene('reply', { workspace: { tabs: [{ id: 't0', accountId: 'home', url: `${home}/chat`, title: '' }] } }, async ({ test, see, heard, keys, width, windows, shot }) => {
  await test('the page', see(RED), 40_000)
  await wait(1500)
  const [, height] = (await hand('size')).split('x').map(Number)
  await hand('click', 110, height - 61)
  await wait(800)
  await shot('list')
  const pad = Math.min(64, Math.max(20, width / 20))
  const before = await windows()
  await hand('click', Math.round(228 + pad - 10 + Math.min(840, width - 236 - 2 * pad + 20) - 24), 164)
  await test('a small window opens', async () => (await windows()) > before, 8000)
  await test('on the conversation', heard('opened'), 5000)
  await wait(2600)
  await keys('hello')
  await shot('window')
  await test('and what is typed goes in it', heard('field:hello'), 5000)
})

shell.stdin.end()
console.log(failed ? `${failed} problems` : 'everything works')
process.exit(failed && expect === '--expect' ? 1 : 0)
