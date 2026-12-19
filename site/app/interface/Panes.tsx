import { useEffect, useRef, useState, type PointerEvent } from 'react'
import { AccountIcon, Icon } from './icons.tsx'
import { send, useShared } from './state.ts'
import { GAP, PANE_BAR, SIDEBAR_CLOSED, SIDEBAR_OPEN, clampRatio, paneRects, viewRect, type Rect } from '../shared/geometry.ts'
import { hostOf, normalizeUrl } from '../shared/url.ts'
import { listed } from '../shared/workspace.ts'
import type { Account, Tab } from '../shared/types.ts'

const place = (r: Rect) => ({ left: r.x, top: r.y, width: r.width, height: r.height })

function useWindowSize() {
  const read = () => ({ width: window.innerWidth, height: window.innerHeight })
  const [size, setSize] = useState(read)
  useEffect(() => {
    const onResize = () => setSize(read())
    window.addEventListener('resize', onResize)
    return () => window.removeEventListener('resize', onResize)
  }, [])
  return size
}

export function Panes() {
  const { state } = useShared()
  const { width, height } = useWindowSize()
  const { panes, ratio, settings } = state
  const rects = paneRects(width, height, panes.length, ratio, settings.sidebarOpen)
  return (
    <>
      {rects.map((rect, index) => {
        const tab = state.tabs.find((item) => item.id === panes[index])
        const account = state.accounts.find((item) => item.id === tab?.accountId)
        const focused = panes.length > 1 && index === state.focused
        return (
          <section key={index} className={`pane${focused ? ' focused' : ''}${panes.length > 1 ? ' split' : ''}`}
            style={{ '--who': account?.color ?? 'var(--quiet)' } as React.CSSProperties}
            onPointerDown={() => index !== state.focused && send({ type: 'pane.focus', index })}>
            <div className="pane-bar" style={{ ...place({ ...rect, height: PANE_BAR }) }}>
              {tab && account && <PaneBar tab={tab} account={account} />}
            </div>
            <div className="pane-view" style={place(viewRect(rect))}>
              {!tab && <EmptyPane index={index} />}
              {tab && state.status[tab.id]?.error && <LoadError tab={tab} />}
            </div>
          </section>
        )
      })}
      {panes.length === 2 && <Divider left={rects[0]!} />}
    </>
  )
}

function PaneBar({ tab, account }: { tab: Tab; account: Account }) {
  const { state, t } = useShared()
  const status = state.status[tab.id]
  const nav = (action: 'back' | 'forward' | 'reload' | 'stop') => () => send({ type: 'tab.nav', id: tab.id, action })
  return (
    <>
      <div className="pane-nav">
        <button className="tool" aria-label={t('back')} title={t('back')} disabled={!status?.canGoBack} onClick={nav('back')}><Icon.back /></button>
        <button className="tool" aria-label={t('forward')} title={t('forward')} disabled={!status?.canGoForward} onClick={nav('forward')}><Icon.forward /></button>
        <button className="tool" aria-label={t(status?.loading ? 'stop' : 'reload')} title={t(status?.loading ? 'stop' : 'reload')}
          onClick={nav(status?.loading ? 'stop' : 'reload')}>{status?.loading ? <Icon.close /> : <Icon.reload />}</button>
      </div>
      <div className="pane-title">
        <span className="who">{account.name}</span>
        <Address key={tab.id} tab={tab} />
      </div>
      <div className="pane-nav end">
        <button className="tool" aria-label={t('editAccount')} title={account.name} onClick={() => send({ type: 'tab.menu', id: tab.id })}><Icon.more /></button>
      </div>
    </>
  )
}

/** Shows the site's host. Click it to see the whole address and type another one. */
function Address({ tab }: { tab: Tab }) {
  const { t } = useShared()
  const [draft, setDraft] = useState<string | null>(null)
  if (draft === null) {
    return <button className="address" title={tab.url} onClick={() => setDraft(tab.url)}>{hostOf(tab.url)}</button>
  }
  const bad = normalizeUrl(draft) === null
  return (
    <form className="address-form" onSubmit={(event) => {
      event.preventDefault()
      if (bad) return
      send({ type: 'tab.go', id: tab.id, url: draft })
      setDraft(null)
    }}>
      <input autoFocus value={draft} aria-label={t('address')} aria-invalid={bad} spellCheck={false}
        onFocus={(e) => e.target.select()} onChange={(e) => setDraft(e.target.value)} onBlur={() => setDraft(null)}
        onKeyDown={(e) => {
          if (e.key !== 'Escape') return
          e.preventDefault()
          setDraft(null)
        }} />
    </form>
  )
}

function EmptyPane({ index }: { index: number }) {
  const { state, t } = useShared()
  const pick = (id: string) => {
    send({ type: 'pane.focus', index })
    send({ type: 'account.open', id })
  }
  return (
    <div className="pane-empty">
      <p>{t('paneEmpty')}</p>
      <div className="pane-choices">
        {state.accounts.filter((account) => listed(state, account.id)).map((account) => (
          <button key={account.id} onClick={() => pick(account.id)}>
            <AccountIcon account={account} size={30} /><span>{account.name}</span>
          </button>
        ))}
      </div>
      <button className="button" onClick={() => {
        send({ type: 'pane.focus', index })
        send({ type: 'screen', screen: 'add' })
      }}>{t('addAccount')}</button>
    </div>
  )
}

function LoadError({ tab }: { tab: Tab }) {
  const { state, t } = useShared()
  return (
    <div className="pane-empty" role="alert">
      <p>{t('loadError')}</p>
      <small>{hostOf(tab.url)}: {state.status[tab.id]?.error}</small>
      <button className="button primary" onClick={() => send({ type: 'tab.nav', id: tab.id, action: 'reload' })}>{t('retry')}</button>
    </div>
  )
}

function Divider({ left }: { left: Rect }) {
  const { state } = useShared()
  const grab = useRef<number | null>(null)
  const frame = useRef(0)
  const area = window.innerWidth - (state.settings.sidebarOpen ? SIDEBAR_OPEN : SIDEBAR_CLOSED) - GAP * 2
  const move = (event: PointerEvent) => {
    if (grab.current === null) return
    const width = event.clientX - grab.current - left.x
    cancelAnimationFrame(frame.current)
    frame.current = requestAnimationFrame(() => send({ type: 'pane.ratio', ratio: clampRatio(width / area) }))
  }
  const end = () => {
    grab.current = null
  }
  return (
    <div className="divider" role="separator" aria-orientation="vertical" tabIndex={0}
      aria-valuenow={Math.round(state.ratio * 100)} aria-valuemin={25} aria-valuemax={75}
      style={{ left: left.x + left.width, top: left.y, width: GAP, height: left.height }}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId)
        grab.current = event.clientX - (left.x + left.width)
      }}
      onPointerMove={move} onPointerUp={end} onPointerCancel={end}
      onDoubleClick={() => send({ type: 'pane.ratio', ratio: 0.5 })}
      onKeyDown={(event) => {
        const step = { ArrowLeft: -0.05, ArrowRight: 0.05 }[event.key]
        if (step) send({ type: 'pane.ratio', ratio: clampRatio(state.ratio + step) })
      }} />
  )
}
