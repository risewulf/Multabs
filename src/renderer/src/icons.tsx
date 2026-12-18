import type { ReactNode } from 'react'
import { siteById } from '../../shared/catalog.ts'
import { hostOf } from '../../shared/url.ts'
import type { Account } from '../../shared/types.ts'

const line = (children: ReactNode, size = 16) => (
  <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5"
    strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
)

export const Icon = {
  plus: () => line(<path d="M8 3v10M3 8h10" />),
  close: () => line(<path d="m4.5 4.5 7 7m0-7-7 7" />, 14),
  back: () => line(<path d="M10 3 5 8l5 5" />),
  forward: () => line(<path d="m6 3 5 5-5 5" />),
  reload: () => line(<path d="M13 8a5 5 0 1 1-1.6-3.7M13 2.5v3h-3" />),
  search: () => line(<path d="M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10Zm3.7-1.3L14 14" />),
  sidebar: () => line(<path d="M4 2.8h8a2 2 0 0 1 2 2v6.4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V4.8a2 2 0 0 1 2-2ZM6.3 2.800v10.4" />),
  settings: () => line(<path d="M2 5h6m4 0h2M2 11h2m4 0h6M10 7a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm-4 6a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z" />),
  sound: () => line(<path d="M2.5 6v4H5l3.5 3V3L5 6H2.500Zm8.5-.5a3.5 3.5 0 0 1 0 5" />, 14),
  muted: () => line(<path d="M2.5 6v4H5l3.5 3V3L5 6H2.500Zm8.5.5 3 3m0-3-3 3" />, 14),
  more: () => line(<path d="M3.5 8h0M8 8h0M12.5 8h0" strokeWidth="2" />),
  globe: () => line(<path d="M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12Zm0 0c1.6-1.5 2.4-3.5 2.4-6S9.6 3.5 8 2C6.4 3.5 5.6 5.5 5.6 8s.8 4.5 2.4 6ZM2.2 8h11.6" />),
}

/** The four ways to split the window, drawn as the layout they produce. */
export function PanesIcon({ count }: { count: number }) {
  const inner = { 1: '', 2: 'M9 3v10', 3: 'M6.7 3v10M11.3 3v10', 4: 'M9 3v10M2 8h14' }[count]
  return (
    <svg width="18" height="16" viewBox="0 0 18 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <rect x="2" y="3" width="14" height="10" rx="2" />
      <path d={inner} />
    </svg>
  )
}

/** Three tabs side by side that read as an m. */
export function Mark({ size = 32 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <path d="M40 20a11 11 0 0 1 22 0v29a5 5 0 0 1-5 5H45a5 5 0 0 1-5-5Z" fill="var(--mark-back)" />
      <path d="M21 20a11 11 0 0 1 22 0v15a5 5 0 0 1-5 5H26a5 5 0 0 1-5-5Z" fill="var(--mark-middle)" />
      <path d="M2 20a11 11 0 0 1 22 0v29a5 5 0 0 1-5 5H7a5 5 0 0 1-5-5Z" fill="var(--accent)" />
    </svg>
  )
}

const luminance = (hex: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }) as [number, number, number]
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

export function SiteIcon({ siteId, url, icon, size = 24 }: { siteId: string | null; url: string; icon?: string; size?: number }) {
  const site = siteId ? siteById.get(siteId) : undefined
  const box = { width: size, height: size, borderRadius: size * 0.27 }
  if (!site && icon) {
    return <span className="site-icon plain" style={box}><img src={icon} alt="" width={size * 0.68} height={size * 0.68} /></span>
  }
  const light = site ? luminance(site.color) : 0
  // Near-black brands would vanish on the dark theme, so they sit on a neutral tile instead.
  const tone = !site || light < 0.025 ? undefined : { background: site.color, color: light > 0.5 ? '#15171B' : '#FFFFFF' }
  return (
    <span className="site-icon" style={{ ...box, ...tone, fontSize: size * 0.48 }}>
      {site?.path
        ? <svg viewBox="0 0 24 24" width={size * 0.58} height={size * 0.58} fill="currentColor" aria-hidden="true"><path d={site.path} /></svg>
        : (site?.name ?? hostOf(url)).charAt(0).toUpperCase()}
    </span>
  )
}

/** Site logo plus the account's colour: how two accounts of one site are told apart. */
export const AccountIcon = ({ account, size = 24 }: { account: Account; size?: number }) => (
  <span className="account-icon" style={{ '--who': account.color, '--dot': `${Math.round(size * 0.42)}px` } as React.CSSProperties}>
    <SiteIcon siteId={account.siteId} url={account.url} icon={account.icon} size={size} />
  </span>
)
