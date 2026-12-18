import { send, useShared } from './state.ts'
import type { Settings } from '../../shared/types.ts'

function Choice<K extends keyof Settings>({ setting, label, options }: {
  setting: K
  label: string
  options: [Settings[K], string][]
}) {
  const { state } = useShared()
  return (
    <div className="choice" role="group" aria-label={label}>
      {options.map(([value, text]) => (
        <button key={String(value)} aria-pressed={state.settings[setting] === value}
          onClick={() => send({ type: 'settings', patch: { [setting]: value } })}>{text}</button>
      ))}
    </div>
  )
}

export function SettingsScreen() {
  const { state, t } = useShared()
  return (
    <div className="sheet settings">
      <h1>{t('settings')}</h1>
      <div className="row"><h2>{t('theme')}</h2>
        <Choice setting="theme" label={t('theme')} options={[['system', t('themeSystem')], ['light', t('themeLight')], ['dark', t('themeDark')]]} />
      </div>
      <div className="row"><h2>{t('language')}</h2>
        <Choice setting="language" label={t('language')} options={[['system', t('languageSystem')], ['fr', 'Français'], ['en', 'English']]} />
      </div>
      <div className="row"><div><h2>{t('sleep')}</h2><p>{t('sleepHint')}</p></div>
        <Choice setting="sleepAfter" label={t('sleep')} options={[[0, t('sleepNever')], [15, t('sleep15')], [60, t('sleep60')], [240, t('sleep240')]]} />
      </div>
      <div className="row text"><h2>{t('privacy')}</h2><p>{t('privacyText')}</p></div>
      <footer>
        <span>Multabs, {t('version').toLowerCase()} {state.version}</span>
        <button className="button primary" onClick={() => send({ type: 'screen', screen: 'panes' })}>{t('done')}</button>
      </footer>
    </div>
  )
}
