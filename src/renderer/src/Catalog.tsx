import { useState } from 'react'
import { AccountIcon, Icon, Mark, SiteIcon } from './icons.tsx'
import { send, useShared } from './state.ts'
import { ACCOUNT_COLORS, CATEGORIES, searchSites, siteById, type Category, type Site } from '../../shared/catalog.ts'
import { hostOf, normalizeUrl } from '../../shared/url.ts'
import type { Account } from '../../shared/types.ts'

type Choice = { siteId: string | null; url: string }

export function Catalog() {
  const { state, t } = useShared()
  const [query, setQuery] = useState('')
  const [category, setCategory] = useState<Category | null>(null)
  const [choice, setChoice] = useState<Choice | null>(null)
  const first = state.accounts.length === 0

  if (choice) return <div className="sheet"><AccountForm choice={choice} onBack={() => setChoice(null)} /></div>

  const address = query.includes('.') || query.startsWith('localhost') ? normalizeUrl(query) : null
  const sites = searchSites(query, query.trim() ? null : category)
  const pick = (site: Site) => setChoice({ siteId: site.id, url: site.url })
  const sections: { key: Category | 'all'; sites: Site[] }[] = query.trim() || category
    ? [{ key: category ?? 'all', sites }]
    : CATEGORIES.map((key) => ({ key, sites: sites.filter((s) => s.category === key) }))

  return (
    <div className="sheet catalog">
      <header className="catalog-head">
        {first && <Mark size={44} />}
        <h1>{t(first ? 'emptyTitle' : 'addAccount')}</h1>
        {first && <p>{t('emptyText')}</p>}
        <form className="search" onSubmit={(event) => {
          event.preventDefault()
          if (address) setChoice({ siteId: null, url: address })
          else if (sites[0]) pick(sites[0])
        }}>
          <Icon.search />
          <input autoFocus type="text" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t('search')}
            aria-label={t('search')} spellCheck={false} autoComplete="off"
            onKeyDown={(e) => {
              if (e.key !== 'Escape' || !query) return
              e.preventDefault()
              setQuery('')
            }} />
        </form>
        <div className="chips" role="group">
          {[null, ...CATEGORIES].map((key) => (
            <button key={key ?? 'all'} aria-pressed={!query.trim() && category === key}
              onClick={() => { setQuery(''); setCategory(key) }}>{t(key ?? 'all')}</button>
          ))}
        </div>
      </header>
      {address && (
        <button className="use-address" onClick={() => setChoice({ siteId: null, url: address })}>
          <Icon.globe /><span><b>{hostOf(address)}</b> {t('openAddressHint')}</span><em>{t('openAddress')}</em>
        </button>
      )}
      {sections.map((section) => section.sites.length > 0 && (
        <section key={section.key}>
          {sections.length > 1 && <h2>{t(section.key)}</h2>}
          <div className="sites">
            {section.sites.map((site) => {
              const mine = state.accounts.filter((a) => a.siteId === site.id)
              return (
                <button key={site.id} className="site" onClick={() => pick(site)}>
                  <SiteIcon siteId={site.id} url={site.url} size={36} />
                  <span>{site.name}</span>
                  {mine.length > 0 && <i className="mine">{mine.slice(0, 4).map((a) => <u key={a.id} style={{ background: a.color }} />)}</i>}
                </button>
              )
            })}
          </div>
        </section>
      ))}
      {sites.length === 0 && !address && (
        <div className="nothing"><p>{t('noResult')}</p><small>{t('noResultHint')}</small></div>
      )}
    </div>
  )
}

/** Names and colours an account: a new one (`choice`) or an existing one (`account`). */
export function AccountForm({ account, choice, onBack }: { account?: Account; choice?: Choice; onBack?: () => void }) {
  const { state, t } = useShared()
  const target = account ?? choice!
  const siteName = siteById.get(target.siteId ?? '')?.name ?? hostOf(target.url)
  const siblings = state.accounts.filter((a) => (target.siteId ? a.siteId === target.siteId : hostOf(a.url) === hostOf(target.url)))
  const freeColor = ACCOUNT_COLORS.find((c) => !siblings.some((a) => a.color === c)) ?? ACCOUNT_COLORS[0]
  const [name, setName] = useState(account?.name ?? '')
  const [color, setColor] = useState(account?.color ?? freeColor)
  const fallback = siblings.length > 0 && !account ? `${siteName} ${siblings.length + 1}` : siteName
  const shownName = name.trim() || fallback
  const preview: Account = { id: '', siteId: target.siteId, url: target.url, icon: account?.icon, name: shownName, color }

  return (
    <form className="account-form" onSubmit={(event) => {
      event.preventDefault()
      send(account
        ? { type: 'account.update', id: account.id, name: shownName, color }
        : { type: 'account.add', siteId: target.siteId, url: target.url, name: shownName, color })
    }}>
      <AccountIcon account={preview} size={72} />
      <h1>{siteName}</h1>
      <label className="field"><span>{t('nameLabel')}</span>
        <input autoFocus value={name} maxLength={60} onChange={(e) => setName(e.target.value)} placeholder={t('namePlaceholder')} />
      </label>
      <fieldset className="field"><legend>{t('colorLabel')}</legend>
        <div className="colors">
          {ACCOUNT_COLORS.map((value) => (
            <label key={value} style={{ '--who': value } as React.CSSProperties}>
              <input type="radio" name="color" value={value} checked={color === value} onChange={() => setColor(value)} aria-label={value} />
            </label>
          ))}
        </div>
      </fieldset>
      <div className="actions">
        <button type="button" className="button" onClick={onBack ?? (() => send({ type: 'screen', screen: 'panes' }))}>{t('cancel')}</button>
        <button type="submit" className="button primary">{t(account ? 'save' : 'create')}</button>
      </div>
    </form>
  )
}
