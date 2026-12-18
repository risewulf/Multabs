import { useEffect, useMemo } from 'react'
import { AccountForm, Catalog } from './Catalog.tsx'
import { Panes } from './Panes.tsx'
import { SettingsScreen } from './Settings.tsx'
import { Sidebar } from './Sidebar.tsx'
import { StateContext, makeShared, send, useAppState } from './state.ts'
import { TitleBar } from './TitleBar.tsx'
import { SIDEBAR_CLOSED, SIDEBAR_OPEN, TITLEBAR } from '../../shared/geometry.ts'

export function Root() {
  const state = useAppState()
  const shared = useMemo(() => (state ? makeShared(state) : null), [state])
  const screen = state?.screen
  const locale = state?.locale

  useEffect(() => {
    if (locale) document.documentElement.lang = locale
  }, [locale])

  useEffect(() => {
    if (!screen || screen === 'panes') return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented) send({ type: 'screen', screen: 'panes' })
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [screen])

  if (!state || !shared) return null
  const editing = state.accounts.find((a) => a.id === state.editing)
  const vars = {
    '--titlebar': `${TITLEBAR}px`,
    '--sidebar': `${state.settings.sidebarOpen ? SIDEBAR_OPEN : SIDEBAR_CLOSED}px`,
  } as React.CSSProperties

  return (
    <StateContext value={shared}>
      <div className="app" style={vars}>
        <TitleBar />
        <Sidebar />
        <main>
          {state.screen === 'panes' && <Panes />}
          {state.screen === 'add' && <Catalog />}
          {state.screen === 'settings' && <SettingsScreen />}
          {state.screen === 'edit' && editing && (
            <div className="sheet"><AccountForm key={editing.id} account={editing} /></div>
          )}
        </main>
      </div>
    </StateContext>
  )
}
