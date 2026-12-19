import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
let seen = 0
const server = createServer((q, r) => { if (q.url === '/') seen ||= Date.now(); r.setHeader('content-type', 'text/html'); r.end('<title>x</title>') })
await new Promise((d) => server.listen(0, d))
const url = `http://localhost:${server.address().port}/`, wait = (ms) => new Promise((d) => setTimeout(d, ms))
const apps = [['old', process.argv[2]], ['new', process.argv[3]]], times = { old: [], new: [] }
for (let i = 0; i < 7; i++) for (const [name, app] of (i + Number(process.argv[4])) % 2 ? apps : [...apps].reverse()) {
  const data = join(tmpdir(), `speed-${name}-${i}`); mkdirSync(data, { recursive: true })
  writeFileSync(join(data, 'multabs.json'), JSON.stringify({ settings: { lookForUpdates: false, blockAds: false }, workspace: { accounts: [{ id: 'a', siteId: null, url, name: 'A', color: '#FF5C38' }], tabs: [{ id: 't', accountId: 'a', url, title: '' }], panes: ['t'], focused: 0, ratio: 0.5 } }))
  seen = 0; const from = Date.now(), child = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data }, stdio: 'ignore' })
  while (!seen && Date.now() - from < 60000) await wait(20)
  times[name].push(seen ? seen - from : -1)
  spawnSync('taskkill', ['/F', '/T', '/PID', String(child.pid)]); await wait(700)
}
for (const name in times) console.log(name, 'first', times[name][0], 'then', times[name].slice(1).sort((a, b) => a - b).join(' '))
process.exit()
