import { app } from 'electron'
import { App } from './app.ts'
import { load } from './store.ts'

app.setName('Multabs')
// Lets tests and portable installs use their own data folder.
const folder = process.env['MULTABS_DATA']
if (folder) app.setPath('userData', folder)

let main: App | undefined
const open = () => {
  main = new App(load())
}

if (!app.requestSingleInstanceLock()) {
  app.quit()
} else {
  app.on('second-instance', () => {
    if (!main || main.win.isDestroyed()) return
    if (main.win.isMinimized()) main.win.restore()
    main.win.focus()
  })
  app.on('window-all-closed', () => app.quit())
  void app.whenReady().then(open)
}
