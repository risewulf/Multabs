// Lets an installed app update itself and checks that it comes back with its user still signed in.
// node tests/update.mjs <path to the app> <signed installer> <version>
//
// Windows only, and only on a computer where Multabs was never used: the installer opens the app again
// the way it does for everyone, so the test needs the app's real folder.
import { spawn, spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const [app, installer, version] = process.argv.slice(2)
const wait = (ms) => new Promise((done) => setTimeout(done, ms))
const visits = []
const server = createServer((request, response) => {
  if (request.url !== '/') return response.writeHead(404).end()
  visits.push(request.headers.cookie ?? '')
  response.writeHead(200, { 'content-type': 'text/html', 'set-cookie': 'session=1; Path=/; HttpOnly; SameSite=Lax' })
  response.end('<title>Update</title>')
})
await new Promise((done) => server.listen(0, done))
const url = `http://localhost:${server.address().port}/`

const data = join(process.env.LOCALAPPDATA, 'xyz.risewulf.multabs')
if (existsSync(join(data, 'multabs.json'))) throw new Error(`Multabs is already used here: ${data}`)
const updates = join(tmpdir(), `multabs-update-${process.pid}`)
mkdirSync(data, { recursive: true })
mkdirSync(updates, { recursive: true })
copyFileSync(installer, join(updates, 'update.bin'))
writeFileSync(join(updates, 'latest.json'), JSON.stringify({
  version, platforms: { 'windows-x86_64': { url: 'https://example.com/setup.exe', signature: readFileSync(`${installer}.sig`, 'utf8') } },
}))
writeFileSync(join(data, 'multabs.json'), JSON.stringify({
  workspace: {
    accounts: [{ id: 'a', siteId: null, url, name: 'A', color: '#FF5C38' }],
    tabs: [{ id: 't', accountId: 'a', url, title: '' }], panes: ['t'], focused: 0, ratio: 0.5,
  },
}))

const before = statSync(app).mtimeMs
const first = spawn(app, [], { env: { ...process.env, MULTABS_UPDATES: updates, MULTABS_LOG: '1' }, stdio: ['ignore', 'ignore', 'inherit'] })
let ended = false
first.on('exit', () => (ended = true))
for (let i = 0; i < 1200 && visits.length < 2; i++) await wait(100)
const taken = existsSync(join(updates, 'installed.json'))
const kept = visits[1]?.includes('session=1') ?? false
const good = taken && ended && visits.length >= 2 && kept
console.log(`${good ? 'ok  ' : 'BAD '} update: taken=${taken} closed=${ended} reopened=${visits.length >= 2} signed in=${kept} replaced=${statSync(app).mtimeMs !== before}`)
if (!good) console.log(spawnSync('tasklist', ['/FI', 'IMAGENAME eq multabs.exe']).stdout.toString())
spawnSync('taskkill', ['/F', '/T', '/IM', 'multabs.exe'])
process.exit(good ? 0 : 1)
