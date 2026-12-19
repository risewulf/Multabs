import { useRef, useState, type PointerEvent } from 'react'
import { AccountIcon, Icon, PanesIcon } from './icons.tsx'
import { send, useShared } from './state.ts'
import { bareTitle } from '../shared/url.ts'
import { listed } from '../shared/workspace.ts'
import type { PaneCount, Tab } from '../shared/types.ts'

const DRAG_THRESHOLD = 6

export function TitleBar() {
  const { state, t } = useShared()
  const drawsLights = state.platform !== 'darwin'
  return (
    <header className={`titlebar${state.platform === 'darwin' && !state.fullscreen ? ' native-lights' : ''}`}>
      {drawsLights && (
        <div className="lights">
          {(['close', 'minimize', 'zoom'] as const).map((action) => (
            <button key={action} className={`light ${action}`} aria-label={t(action)} title={t(action)}
              onClick={() => send({ type: 'window', action })}>
              <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
                <path d={{ close: 'm3.8 3.8 4.4 4.400m0-4.4-4.4 4.4', minimize: 'M3 6h6', zoom: 'M6 3v6M3 6h6' }[action]} />
              </svg>
            </button>
          ))}
        </div>
      )}
      <button className="tool" title={t('toggleSidebar')} aria-label={t('toggleSidebar')}
        onClick={() => send({ type: 'settings', patch: { sidebarOpen: !state.settings.sidebarOpen } })}>
        <Icon.sidebar />
      </button>
      <TabStrip />
      <button className="tool" title={t('addAccount')} aria-label={t('addAccount')}
        onClick={() => send({ type: 'screen', screen: 'add' })}>
        <Icon.plus />
      </button>
      <div className="drag-space" />
      <div className="segmented" role="group">
        {([1, 2, 3, 4] as PaneCount[]).map((count) => {
          const label = t(`panes${count}`)
          return (
            <button key={count} title={label} aria-label={label} aria-pressed={state.panes.length === count}
              onClick={() => send({ type: 'pane.count', count })}>
              <PanesIcon count={count} />
            </button>
          )
        })}
      </div>
    </header>
  )
}

type Drag = { id: string; from: number; to: number; offset: number }

function TabStrip() {
  const { state, t } = useShared()
  const strip = useRef<HTMLDivElement>(null)
  const start = useRef<{ x: number; pitch: number; index: number } | null>(null)
  const [drag, setDrag] = useState<Drag | null>(null)
  const tabs = state.tabs.filter((tab) => listed(state, tab.accountId))

  const down = (event: PointerEvent<HTMLDivElement>, tab: Tab, index: number) => {
    if (event.button !== 0 || (event.target as Element).closest('.tab-close')) return
    send({ type: 'tab.open', id: tab.id })
    const [a, b] = [...strip.current!.children] as HTMLElement[]
    start.current = { x: event.clientX, pitch: b ? b.offsetLeft - a!.offsetLeft : a!.offsetWidth, index }
    event.currentTarget.setPointerCapture(event.pointerId)
  }
  const move = (event: PointerEvent, tab: Tab) => {
    const from = start.current
    if (!from) return
    const raw = event.clientX - from.x
    if (!drag && Math.abs(raw) < DRAG_THRESHOLD) return
    const offset = Math.min((tabs.length - 1 - from.index) * from.pitch, Math.max(-from.index * from.pitch, raw))
    setDrag({ id: tab.id, from: from.index, to: from.index + Math.round(offset / from.pitch), offset })
  }
  const up = () => {
    if (drag && drag.to !== drag.from) send({ type: 'tab.move', id: drag.id, index: drag.to })
    start.current = null
    setDrag(null)
  }
  const shift = (index: number) => {
    if (!drag || !start.current) return 0
    if (index > drag.from && index <= drag.to) return -start.current.pitch
    if (index < drag.from && index >= drag.to) return start.current.pitch
    return 0
  }

  return (
    <div className={`tabs${drag ? ' dragging' : ''}`} ref={strip} role="tablist" aria-label={t('tabs')}>
      {tabs.map((tab, index) => {
        const account = state.accounts.find((a) => a.id === tab.accountId)
        const status = state.status[tab.id]
        if (!account) return null
        const pane = state.panes.indexOf(tab.id)
        const front = state.screen === 'panes' && pane === state.focused
        const held = drag?.id === tab.id
        return (
          <div key={tab.id} role="tab" tabIndex={0} aria-selected={front} title={`${account.name} – ${tab.title}`}
            className={['tab', front && 'front', pane >= 0 && 'shown', held && 'held', status?.asleep && 'asleep'].filter(Boolean).join(' ')}
            style={{ transform: `translateX(${held ? drag.offset : shift(index)}px)` }}
            onPointerDown={(e) => down(e, tab, index)} onPointerMove={(e) => move(e, tab)} onPointerUp={up} onPointerCancel={up}
            onAuxClick={(e) => e.button === 1 && send({ type: 'tab.close', id: tab.id })}
            onContextMenu={() => send({ type: 'tab.menu', id: tab.id })}
            onKeyDown={(e) => (e.key === 'Enter' || e.key === ' ') && send({ type: 'tab.open', id: tab.id })}>
            <AccountIcon account={account} size={18} />
            <span className="tab-text"><b>{account.name}</b> {bareTitle(tab.title)}</span>
            {status?.audible && <span className="tab-sound">{account.muted ? <Icon.muted /> : <Icon.sound />}</span>}
            {!!status?.unread && <span className="count" aria-label={t('unread', { n: status.unread })}>{status.unread > 99 ? '99+' : status.unread}</span>}
            <button className="tab-close" tabIndex={-1} aria-label={t('closeTab')} title={t('closeTab')}
              onClick={() => send({ type: 'tab.close', id: tab.id })}><Icon.close /></button>
            {status?.loading && <i className="tab-progress" />}
          </div>
        )
      })}
    </div>
  )
}
