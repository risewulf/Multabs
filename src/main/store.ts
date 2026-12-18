import { app } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { reviveWorkspace } from '../shared/workspace.ts'
import type { Settings, Workspace } from '../shared/types.ts'

export type Saved = {
  workspace: Workspace
  settings: Settings
  bounds: { x?: number; y?: number; width: number; height: number; maximized: boolean }
  /** "accountId origin permission" → what the user answered. */
  permissions: Record<string, boolean>
}

export const defaultSettings: Settings = { theme: 'system', language: 'system', sleepAfter: 0, sidebarOpen: true }

const oneOf = <T>(value: unknown, options: readonly T[], fallback: T) =>
  options.includes(value as T) ? (value as T) : fallback

export function reviveSettings(input: unknown, base = defaultSettings): Settings {
  const raw = { ...base, ...(input as Partial<Settings>) }
  return {
    theme: oneOf(raw.theme, ['system', 'light', 'dark'], base.theme),
    language: oneOf(raw.language, ['system', 'en', 'fr'], base.language),
    sleepAfter: oneOf(raw.sleepAfter, [0, 15, 60, 240], base.sleepAfter),
    sidebarOpen: typeof raw.sidebarOpen === 'boolean' ? raw.sidebarOpen : base.sidebarOpen,
  }
}

const file = () => join(app.getPath('userData'), 'multabs.json')

export function load(): Saved {
  let raw: Partial<Saved> = {}
  if (existsSync(file())) {
    try {
      raw = JSON.parse(readFileSync(file(), 'utf8')) as Partial<Saved>
    } catch {
      // Keep the unreadable file: it lists the user's accounts.
      renameSync(file(), `${file()}.broken-${Date.now()}`)
    }
  }
  const b = raw.bounds
  return {
    workspace: reviveWorkspace(raw.workspace),
    settings: reviveSettings(raw.settings),
    bounds: b && b.width > 0 && b.height > 0 ? b : { width: 1320, height: 840, maximized: false },
    permissions: raw.permissions && typeof raw.permissions === 'object' ? raw.permissions : {},
  }
}

export function save(data: Saved) {
  mkdirSync(app.getPath('userData'), { recursive: true })
  const temporary = `${file()}.tmp`
  writeFileSync(temporary, JSON.stringify(data), { mode: 0o600 })
  renameSync(temporary, file())
}
