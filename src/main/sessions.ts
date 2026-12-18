import { app, safeStorage, session, type Cookie, type Session } from 'electron'
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { plainUserAgent } from '../shared/url.ts'

const FLUSH_EVERY = 15_000
const SAVE_AFTER = 1_000
const QUIT_LIMIT = 3_000

export const partitionOf = (accountId: string) => `persist:account-${accountId}`
const folder = () => join(app.getPath('userData'), 'sessions')
const fileOf = (accountId: string) => join(folder(), accountId)

/**
 * Keeps every account signed in across restarts.
 *
 * Chromium alone is not enough: it forgets cookies that have no expiry date when the app closes, and
 * many sites use those to sign people in. It also writes local storage late, so a crash or a system
 * shutdown loses it. This keeps an encrypted copy of the first and forces the second to disk.
 */
export class Sessions {
  private open = new Map<string, Promise<Session>>()
  private pending = new Map<string, NodeJS.Timeout>()

  constructor() {
    if (process.platform === 'linux') safeStorage.setUsePlainTextEncryption(true)
    setInterval(() => this.each((ses) => ses.flushStorageData()), FLUSH_EVERY).unref()
  }

  /** The account's session, ready to load pages. `setUp` runs once, before anything loads. */
  get(accountId: string, setUp: (ses: Session) => void): Promise<Session> {
    const known = this.open.get(accountId)
    if (known) return known
    const ses = session.fromPartition(partitionOf(accountId))
    ses.setUserAgent(plainUserAgent(ses.getUserAgent(), app.getName()))
    setUp(ses)
    const ready = this.restore(accountId, ses).then(() => {
      ses.cookies.on('changed', () => this.saveSoon(accountId, ses))
      return ses
    })
    this.open.set(accountId, ready)
    return ready
  }

  /** Writes everything to disk. Never holds the app open for more than a few seconds. */
  async flush() {
    const work = [...this.open].map(async ([accountId, ready]) => {
      const ses = await ready
      ses.flushStorageData()
      await this.save(accountId, ses)
    })
    await Promise.race([Promise.allSettled(work), new Promise((done) => setTimeout(done, QUIT_LIMIT))])
  }

  async forget(accountId: string) {
    clearTimeout(this.pending.get(accountId))
    this.pending.delete(accountId)
    this.open.delete(accountId)
    const ses = session.fromPartition(partitionOf(accountId))
    ses.cookies.removeAllListeners('changed')
    await ses.clearStorageData()
    await ses.clearCache()
    await ses.clearAuthCache()
    rmSync(fileOf(accountId), { force: true })
  }

  private each(run: (ses: Session) => void) {
    for (const ready of this.open.values()) void ready.then(run)
  }

  private saveSoon(accountId: string, ses: Session) {
    if (this.pending.has(accountId)) return
    this.pending.set(accountId, setTimeout(() => void this.save(accountId, ses).catch(() => {}), SAVE_AFTER))
  }

  private async save(accountId: string, ses: Session) {
    clearTimeout(this.pending.get(accountId))
    this.pending.delete(accountId)
    await ses.cookies.flushStore()
    if (!safeStorage.isEncryptionAvailable()) return
    const cookies = await ses.cookies.get({ session: true })
    // The account may have been removed while the cookies were being read.
    if (!this.open.has(accountId)) return
    mkdirSync(folder(), { recursive: true })
    const temporary = `${fileOf(accountId)}.tmp`
    writeFileSync(temporary, safeStorage.encryptString(JSON.stringify(cookies)), { mode: 0o600 })
    renameSync(temporary, fileOf(accountId))
  }

  private async restore(accountId: string, ses: Session) {
    let cookies: Cookie[]
    try {
      cookies = JSON.parse(safeStorage.decryptString(readFileSync(fileOf(accountId)))) as Cookie[]
    } catch {
      return // Nothing saved yet, or written by another system account.
    }
    await Promise.allSettled(cookies.map(({ name, value, domain = '', path = '/', secure, httpOnly, sameSite, hostOnly }) =>
      ses.cookies.set({
        url: `${secure ? 'https' : 'http'}://${domain.replace(/^\./, '')}${path}`,
        name, value, path, secure, httpOnly, sameSite,
        // A host-only cookie must not name its domain, or it would widen to the subdomains.
        ...(hostOnly ? {} : { domain }),
      })))
  }
}
