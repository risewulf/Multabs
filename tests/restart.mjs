// Opens a built app twice on the same data and checks that a site still knows the visitor.
// node tests/restart.mjs <path to the app> [--expect]
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const [app, expect] = process.argv.slice(2)
const windows = process.platform === 'win32'
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

/** A site that signs visitors in three ways and notes which ones they come back with. */
async function site() {
  const seen = {}
  const server = createServer((request, response) => {
    const url = new URL(request.url, 'http://localhost')
    if (url.pathname === '/storage') Object.assign(seen, { storage: url.searchParams.get('kept') === 'true', readable: url.searchParams.get('readable') === 'true' })
    if (url.pathname !== '/') return response.writeHead(url.pathname === '/storage' ? 204 : 404).end()
    const cookies = request.headers.cookie ?? ''
    seen.lasting = cookies.includes('lasting=1')
    seen.session = cookies.includes('session=1')
    response.writeHead(200, {
      'content-type': 'text/html',
      'set-cookie': ['lasting=1; Max-Age=999999; Path=/; HttpOnly', 'session=1; Path=/; HttpOnly; SameSite=Lax', ...(cookies.includes('readable=1') ? [] : ['readable=1; Path=/'])],
    })
    response.end(`<title>Restart</title><script>
      const kept = localStorage.getItem('token') === '1'
      localStorage.setItem('token', '1')
      // Many sites read one of their own cookies to protect what people send.
      fetch('/storage?kept=' + kept + '&readable=' + document.cookie.includes('readable=1'))
    </script>`)
  })
  await new Promise((done) => server.listen(0, done))
  return { seen, server, url: `http://localhost:${server.address().port}/` }
}

async function start(data, seen) {
  for (const key of Object.keys(seen)) delete seen[key]
  const child = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data }, stdio: ['ignore', 'ignore', process.env.MULTABS_LOG ? 'inherit' : 'ignore'] })
  // A machine that has just started can need a long time for its first page.
  const from = Date.now()
  while (Date.now() - from < 60_000 && seen.storage === undefined) await wait(100)
  if (Date.now() - from > 10_000) console.log(`slow: the page took ${Date.now() - from} ms`)
  return child
}

async function stop(child, how) {
  const gone = new Promise((done) => child.on('exit', done))
  if (windows) spawnSync('taskkill', [...(how === 'killed' ? ['/F', '/T'] : []), '/PID', String(child.pid)])
  else child.kill(how === 'killed' ? 'SIGKILL' : 'SIGTERM')
  const closed = await Promise.race([gone.then(() => true), wait(8000).then(() => false)])
  if (!closed) spawnSync(windows ? 'taskkill' : 'kill', windows ? ['/F', '/T', '/PID', String(child.pid)] : ['-9', String(child.pid)])
  await wait(800)
  return closed
}

async function check(how, uptime) {
  const data = join(tmpdir(), `multabs-restart-${process.pid}-${how}-${uptime}`)
  const { seen, server, url } = await site()
  mkdirSync(data, { recursive: true })
  const workspace = {
    accounts: [{ id: 'a', siteId: null, url, name: 'A', color: '#FF5C38' }],
    tabs: [{ id: 't', accountId: 'a', url, title: '' }], panes: ['t'], focused: 0, ratio: 0.5,
  }
  writeFileSync(join(data, 'multabs.json'), JSON.stringify({ workspace }))
  const first = await start(data, seen)
  const opened = seen.storage === false
  await wait(uptime)
  const closed = await stop(first, how)
  const second = await start(data, seen)
  const kept = { ...seen }
  await stop(second, 'killed')
  server.close()
  rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 })
  const good = opened && closed && kept.lasting && kept.session && kept.storage && kept.readable
  console.log(`${good ? 'ok  ' : 'LOST'} ${how} after ${uptime} ms: opened=${opened} exited=${closed} lasting=${kept.lasting} session=${kept.session} storage=${kept.storage} readable=${kept.readable}`)
  return good
}

const results = await Promise.all([check('closed', 500), check('closed', 4000), check('killed', 20_000)])
process.exit(results.every(Boolean) || expect !== '--expect' ? 0 : 1)
