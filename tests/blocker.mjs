// Opens a built app on a page with an ad and checks that the ad is never asked for, unless the site is allowed.
// Also checks that the filter lists are left alone when the blocker is off.
// node tests/blocker.mjs <path to the app>
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const app = process.argv[2]
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

async function visit(adsAllowed, blockAds = true) {
  const asked = new Set()
  const server = createServer((request, response) => {
    asked.add(request.url)
    const script = request.url.endsWith('.js')
    response.writeHead(200, { 'content-type': script ? 'text/javascript' : 'text/html' })
    // The scripts come a little later, as they do on most pages, and from another site.
    response.end(script ? '' : `<title>News</title><p>News</p><script>setTimeout(() => {
      for (const name of ['advert-test.js', 'article.js']) {
        const script = document.createElement('script')
        script.src = 'http://127.0.0.1:' + location.port + '/' + name
        document.head.append(script)
      }
    }, 2500)</script>`)
  })
  await new Promise((done) => server.listen(0, done))
  const url = `http://localhost:${server.address().port}/`
  const data = join(tmpdir(), `multabs-blocker-${process.pid}-${adsAllowed.length}-${blockAds}`)
  mkdirSync(blockAds ? join(data, 'filters') : data, { recursive: true })
  for (const name of !blockAds ? [] : ['easylist.txt', 'easyprivacy.txt', 'liste_fr.txt']) {
    writeFileSync(join(data, 'filters', name), '[Adblock Plus 2.0]\n/advert-test.js$script\n')
  }
  writeFileSync(join(data, 'multabs.json'), JSON.stringify({
    settings: { adsAllowed, blockAds },
    workspace: {
      accounts: [{ id: 'a', siteId: null, url, name: 'A', color: '#FF5C38' }],
      tabs: [{ id: 't', accountId: 'a', url, title: '' }], panes: ['t'], focused: 0, ratio: 0.5,
    },
  }))
  const child = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data }, stdio: 'ignore' })
  for (let i = 0; i < 400 && !asked.has('/article.js'); i++) await wait(100)
  await wait(1500)
  if (process.platform === 'win32') spawnSync('taskkill', ['/F', '/T', '/PID', String(child.pid)])
  else child.kill('SIGKILL')
  server.close()
  await wait(500)
  const lists = existsSync(join(data, 'filters'))
  rmSync(data, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 })
  return { opened: asked.has('/'), page: asked.has('/article.js'), ad: asked.has('/advert-test.js'), lists }
}

const [blocked, allowed, off] = await Promise.all([visit([]), visit(['localhost']), visit([], false)])
const good = blocked.page && !blocked.ad && allowed.page && allowed.ad && off.page && off.ad && !off.lists
console.log(`${good ? 'ok  ' : 'BAD '} blocked: opened=${blocked.opened} page=${blocked.page} ad=${blocked.ad}; allowed site: opened=${allowed.opened} page=${allowed.page} ad=${allowed.ad}; turned off: page=${off.page} ad=${off.ad} lists=${off.lists}`)
process.exit(good ? 0 : 1)
