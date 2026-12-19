// Uses a built app like a person would and reads the screen: each page must be there whatever happens to it.
// node tests/pages.mjs <path to the app> [--expect]   (Windows only)
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'

const [app, expect] = process.argv.slice(2)
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

/** The mouse, the screen and the processes, through one PowerShell that stays open. */
function hands() {
  const shell = spawn('powershell', ['-NoProfile', '-File', join(import.meta.dirname, 'hands.ps1')], { stdio: ['pipe', 'pipe', 'inherit'] })
  const answers = createInterface({ input: shell.stdout })[Symbol.asyncIterator]()
  let line = Promise.resolve()
  const ask = (...words) => (line = line.then(async () => {
    shell.stdin.write(`${words.join('|')}\n`)
    return (await answers.next()).value
  }))
  return { ask, end: () => shell.stdin.end() }
}

/** Two sites, each a single colour. */
async function site(color) {
  const seen = { visits: 0, popup: false, known: false, told: false, signedIn: false }
  const pages = {
    // A click signs in through a small window, as Google and many others do.
    '/': `<title>${color}</title><style>html { background: ${color}; height: 100% }</style><script>
      onclick = () => open('/popup', 'login', 'width=420,height=360')
      onmessage = (event) => event.data === 'signed in' && fetch('/told')
    </script>`,
    '/popup': `<title>Sign in</title><script>
      setTimeout(() => { opener?.postMessage('signed in', '*'); setTimeout(close, 500) }, 800)
    </script>`,
    '/told': '',
  }
  const server = createServer((request, response) => {
    const known = (request.headers.cookie ?? '').includes('account=1')
    if (request.url === '/') Object.assign(seen, { visits: seen.visits + 1, signedIn: known })
    if (request.url === '/popup') Object.assign(seen, { popup: true, known })
    if (request.url === '/told') seen.told = true
    const page = pages[request.url]
    response.writeHead(page === undefined ? 404 : 200, { 'content-type': 'text/html', 'set-cookie': 'account=1; Path=/; HttpOnly' })
    response.end(page)
  })
  await new Promise((done) => server.listen(0, done))
  return { color, server, url: `http://localhost:${server.address().port}/`, seen }
}

const hand = hands()
const pictures = resolve('pictures')
mkdirSync(pictures, { recursive: true })
let failed = 0

/** Opens the app with one tab for each site and gives what is needed to use it. */
async function open(name) {
  const data = join(tmpdir(), `multabs-pages-${process.pid}-${name}`)
  const sites = [await site('#c81e1e'), await site('#1e78c8')]
  mkdirSync(data, { recursive: true })
  writeFileSync(join(data, 'multabs.json'), JSON.stringify({
    settings: { theme: 'dark', language: 'en', lookForUpdates: false },
    workspace: {
      accounts: sites.map(({ url }, i) => ({ id: `a${i}`, siteId: null, url, name: `A${i}`, color: '#FF5C38' })),
      tabs: sites.map(({ url }, i) => ({ id: `t${i}`, accountId: `a${i}`, url, title: '' })), panes: ['t0'], focused: 0, ratio: 0.5,
    },
  }))
  const child = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data }, stdio: ['ignore', 'ignore', process.env.MULTABS_LOG ? 'inherit' : 'ignore'] })
  for (let i = 0; i < 100 && (await hand.ask('window', child.pid)) === 'none'; i++) await wait(200)
  /** Waits for a colour in the middle of the page. */
  const see = async (color, time = 25_000) => {
    let seen
    for (const end = Date.now() + time; Date.now() < end; await wait(150)) {
      seen = await hand.ask('pixel')
      if (seen === color) return seen
    }
    return seen
  }
  const tab = (index) => hand.ask('click', index ? 400 : 200, 24)
  const check = async (what, index, time) => {
    const start = Date.now()
    const seen = await see(sites[index].color, time)
    const good = seen === sites[index].color
    // The machines that run this are sometimes slow. That is not a page that never comes, but worth knowing.
    const slow = Date.now() - start > 4000 ? `, slowly: ${Date.now() - start} ms` : ''
    if (!good) failed++
    console.log(`${good ? 'ok   ' : 'EMPTY'} ${name}: ${what}${good ? slow : ` (saw ${seen})`}`)
    if (!good) await hand.ask('picture', join(pictures, `${name}-${failed}.png`))
    return good
  }
  /** Ends the processes of one kind, of the engine of the pages or of the one of the interface. */
  const end = async (type, pages) => {
    const all = JSON.parse(await hand.ask('engine')).map(({ id, line }) => ({ id, type: /--type=(\S+)/.exec(line)?.[1] ?? 'browser', pages: line.includes(join(data, 'web')) }))
    const victims = all.filter((p) => p.type === type && p.pages === pages)
    if (!victims.length) throw new Error(`no ${type} to end`)
    for (const { id } of victims) await hand.ask('end', id)
    // The old picture stays on screen for a moment.
    await wait(1500)
  }
  const test = (what, good, detail = '') => {
    if (!good) failed++
    console.log(`${good ? 'ok   ' : 'BAD  '} ${name}: ${what} ${detail}`)
  }
  const windows = async () => Number(await hand.ask('count', child.pid))
  const reload = () => hand.ask('click', 306, 65)
  const close = async () => {
    spawnSync('taskkill', ['/F', '/T', '/PID', String(child.pid)])
    sites.forEach(({ server }) => server.close())
    if (existsSync(join(data, 'crashes.txt'))) console.log(readFileSync(join(data, 'crashes.txt'), 'utf8').trim().replace(/^/gm, '      '))
    await wait(800)
    rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 })
  }
  return { sites, see, tab, check, test, end, windows, reload, close, alive: () => child.exitCode === null }
}

async function scene(name, play) {
  const view = await open(name)
  try {
    if (await view.check('first page', 0, 40_000)) await play(view)
    if (!view.alive()) console.log(`DEAD  ${name}: the app is gone`)
  } catch (error) {
    failed++
    console.log(`BAD   ${name}: ${error.message}`)
  }
  await view.close()
}

await scene('daily', async ({ tab, check }) => {
  await tab(1)
  await check('second page', 1)
  for (let i = 0; i < 31; i++) {
    await tab(i % 2)
    await wait(60)
  }
  await check('after quick changes', 0)
  for (const [what, ...modes] of [['minimised', 6, 9], ['maximised', 3], ['smaller again', 9], ['hidden', 0, 5]]) {
    for (const mode of modes) {
      await hand.ask('show', mode)
      await wait(1500)
    }
    await check(`${what}, page in front`, 0)
    await tab(1)
    await check(`${what}, other page`, 1)
    await tab(0)
    await check(`${what}, back`, 0)
  }
})

await scene('sign-in window', async ({ sites, tab, check, test, windows }) => {
  const before = await windows()
  await hand.ask('click', 600, 300)
  for (let i = 0; i < 50 && !sites[0].seen.told; i++) await wait(100)
  await wait(2000)
  const { popup, known, told } = sites[0].seen
  test('it opens on its page', popup)
  test('it knows the account', known)
  test('the page hears from it', told)
  test('it closes by itself', (await windows()) === before, `(${before} windows, then ${await windows()})`)
  await check('page after it', 0)
  await tab(1)
  await check('other page', 1)
})

for (const [what, type, pages] of [
  ['a page', 'renderer', true], ['the graphics', 'gpu-process', true], ['the engine', 'browser', true],
  ['the interface', 'renderer', false], ['the engine of the interface', 'browser', false],
]) {
  await scene(`${what} dies`, async ({ sites, tab, check, test, end, reload }) => {
    await tab(1)
    await check('second page', 1)
    // Long enough for the sessions to be saved.
    if (type === 'browser') await wait(17_000)
    await end(type, pages)
    await check('page in front', 1)
    if (type === 'browser') test('the hidden page came back too', sites[0].seen.visits === 2, `(${sites[0].seen.visits} visits)`)
    await tab(0)
    await check('other page', 0)
    test('still signed in', sites[0].seen.signedIn || type !== 'browser' || !pages)
    await reload()
    await check('after a reload', 0)
    await tab(1)
    await check('back', 1)
  })
}

await scene('a page that keeps dying', async ({ see, check, test, end, reload }) => {
  for (let i = 1; i <= 4; i++) {
    await end('renderer', true)
    if (i < 4) await check(`back after ${i}`, 0)
  }
  await wait(3000)
  await hand.ask('picture', join(pictures, 'stopped.png'))
  test('it stops and says so', (await see('#1a1d22', 2000)) === '#1a1d22')
  await reload()
  await check('reloaded by hand', 0)
})

hand.end()
console.log(failed ? `${failed} problems` : 'every page was there')
process.exit(failed && expect === '--expect' ? 1 : 0)
