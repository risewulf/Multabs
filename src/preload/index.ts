import { contextBridge, ipcRenderer } from 'electron'
import type { AppState, Bridge } from '../shared/types.ts'

const bridge: Bridge = {
  getState: () => ipcRenderer.invoke('state'),
  onState: (listener) => {
    const handler = (_event: unknown, state: AppState) => listener(state)
    ipcRenderer.on('state', handler)
    return () => ipcRenderer.off('state', handler)
  },
  send: (command) => ipcRenderer.send('command', command),
}

contextBridge.exposeInMainWorld('multabs', bridge)
