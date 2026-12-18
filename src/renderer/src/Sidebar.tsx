import { AccountIcon, Icon } from './icons.tsx'
import { send, useShared } from './state.ts'
import { siteById } from '../../shared/catalog.ts'
import { hostOf } from '../../shared/url.ts'
import type { Account } from '../../shared/types.ts'

const siteName = (account: Account) => siteById.get(account.siteId ?? '')?.name ?? hostOf(account.url)

export function Sidebar() {
  const { state, t } = useShared()
  const open = state.settings.sidebarOpen
  const front = state.screen === 'panes' ? state.tabs.find((tab) => tab.id === state.panes[state.focused])?.accountId : null

  // Accounts of one site sit together, sites in the order they were first added.
  const groups = new Map<string, Account[]>()
  for (const account of state.accounts) {
    const key = siteName(account)
    groups.set(key, [...(groups.get(key) ?? []), account])
  }

  return (
    <nav className={`sidebar${open ? ' open' : ''}`} aria-label={t('accounts')}>
      <div className="account-list">
        {[...groups].map(([site, accounts]) => (
          <div className="group" key={site}>
            {open && <h2>{site}</h2>}
            {accounts.map((account) => {
              const tabs = state.tabs.filter((tab) => tab.accountId === account.id)
              const unread = tabs.reduce((sum, tab) => sum + (state.status[tab.id]?.unread ?? 0), 0)
              return (
                <button key={account.id} className={`account${account.id === front ? ' front' : ''}`}
                  aria-current={account.id === front || undefined} title={open ? undefined : `${account.name} – ${site}`}
                  aria-label={`${account.name}, ${site}`}
                  onClick={() => send({ type: 'account.open', id: account.id })}
                  onContextMenu={() => send({ type: 'account.menu', id: account.id })}>
                  <AccountIcon account={account} size={open ? 26 : 34} />
                  {open && <span className="account-name">{account.name}</span>}
                  {open && account.muted && <Icon.muted />}
                  {unread > 0 && <span className="count">{unread > 99 ? '99+' : unread}</span>}
                </button>
              )
            })}
          </div>
        ))}
      </div>
      <div className="sidebar-foot">
        <button className={state.screen === 'add' ? 'front' : ''} title={t('addAccount')} aria-label={t('addAccount')}
          onClick={() => send({ type: 'screen', screen: 'add' })}><Icon.plus />{open && t('addAccount')}</button>
        <button className={state.screen === 'settings' ? 'front' : ''} title={t('settings')} aria-label={t('settings')}
          onClick={() => send({ type: 'screen', screen: 'settings' })}><Icon.settings />{open && t('settings')}</button>
      </div>
    </nav>
  )
}
