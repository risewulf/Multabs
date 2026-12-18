/** Turns what a person types into an http(s) address, or null when it cannot be one. */
export function normalizeUrl(input: string): string | null {
  const text = input.trim()
  if (!text || /\s/.test(text)) return null
  const hasScheme = /^[a-z][a-z0-9+.-]*:\/\//i.test(text)
  const isLocal = /^(localhost|\d{1,3}(\.\d{1,3}){3})(:\d+)?(\/|$)/i.test(text)
  let url: URL
  try {
    url = new URL(hasScheme ? text : `${isLocal ? 'http' : 'https'}://${text}`)
  } catch {
    return null
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return null
  if (url.username || url.password) return null
  if (!isLocal && !hasScheme && !url.hostname.includes('.')) return null
  return url.href
}

export const isWebUrl = (url: string) => /^https?:\/\//i.test(url)

export function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return url
  }
}

/** Sites put their unread count in the page title: "(3) Inbox", "Inbox (3) - me@…". */
export function unreadFromTitle(title: string): number {
  const match = /^\((\d{1,4})\+?\)/.exec(title) ?? /^[^()]{1,40} \((\d{1,3}(?:[,. ]\d{3})*|\d{1,4})\) [-–]/.exec(title)
  if (match) return Number(match[1]!.replace(/\D/g, ''))
  return /^[•●]/.test(title) ? 1 : 0
}

/** The title without the count, which the tab already shows as a badge. */
export const bareTitle = (title: string) => title.replace(/^(\(\d{1,4}\+?\)|[•●])\s*/, '')

/** Chrome's own user agent, without the tokens Electron adds. Some login pages refuse those. */
export const plainUserAgent = (ua: string, appName: string) =>
  ua
    .split(' ')
    .filter((part) => !/^electron\//i.test(part) && !part.toLowerCase().startsWith(`${appName.toLowerCase()}/`))
    .join(' ')
