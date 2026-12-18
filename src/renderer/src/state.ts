import { createContext, useContext, useEffect, useState } from 'react'
import { translator, type Translate } from '../../shared/i18n.ts'
import type { AppState, Bridge, Command } from '../../shared/types.ts'

declare global {
  interface Window {
    multabs: Bridge
  }
}

export const send = (command: Command) => window.multabs.send(command)

export function useAppState(): AppState | null {
  const [state, setState] = useState<AppState | null>(null)
  useEffect(() => {
    const off = window.multabs.onState(setState)
    void window.multabs.getState().then((first) => setState((current) => current ?? first))
    return off
  }, [])
  return state
}

type Shared = { state: AppState; t: Translate }
export const StateContext = createContext<Shared | null>(null)
export const useShared = () => useContext(StateContext)!
export const makeShared = (state: AppState): Shared => ({ state, t: translator(state.locale) })
