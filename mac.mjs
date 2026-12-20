// A look at the app on a real Mac: the first screen, then a page with the real lists.
import { spawn, spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync, existsSync, readdirSync } from 'node:fs'
import { createServer } from 'node:http'
const app = process.argv[2], wait = (ms) => new Promise((d) => setTimeout(d, ms)), heard = []
const server = createServer((q, r) => { const u = new URL(q.url, 'http://x'); if (u.pathname === '/say') { heard.push(u.searchParams.get('t')); return r.end() }
  r.setHeader('content-type', 'text/html'); r.end(`<title>News</title><h1>News</h1><script>const say = (t) => fetch('/say?t=' + t); setInterval(() => { for (const [n, u] of [['ad', 'https://securepubads.g.doubleclick.net/tag/js/gpt.js'], ['jquery', 'https://code.jquery.com/jquery-3.7.1.min.js']]) { const s = document.createElement('script'); s.src = u + '?' + Math.random(); s.onload = () => say(n + ':loaded'); s.onerror = () => say(n + ':refused'); document.head.append(s) } }, 4000)</script>`) })
await new Promise((d) => server.listen(0, d)); const url = `http://localhost:${server.address().port}/`
const run = async (name, saved, ms) => { const data = `/tmp/look-${name}`; mkdirSync(data, { recursive: true }); if (saved) writeFileSync(data + '/multabs.json', JSON.stringify(saved))
  const p = spawn(app, [], { env: { ...process.env, MULTABS_DATA: data, MULTABS_LOG: '1' }, stdio: ['ignore', 'ignore', 'inherit'] }); await wait(ms); if (process.platform === 'darwin') spawnSync('screencapture', ['-x', `pictures/${name}.png`]); console.log(name, existsSync(data + '/filters') ? readdirSync(data + '/filters').join() : ''); p.kill('SIGTERM'); await wait(1500) }
await run('welcome', null, 9000)
await run('news', { settings: { lookForUpdates: false }, workspace: { accounts: [{ id: 'a', siteId: null, url, name: 'A', color: '#FF5C38' }], tabs: [{ id: 't', accountId: 'a', url, title: '' }], panes: ['t'], focused: 0, ratio: 0.5 } }, 45000)
console.log(heard.join(' ')); process.exit()
