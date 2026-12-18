import { useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/inter'
import '../../src/renderer/src/styles.css'
import './demo.css'
import { Root } from '../../src/renderer/src/App.tsx'
import { SiteIcon } from '../../src/renderer/src/icons.tsx'
import { siteById } from '../../src/shared/catalog.ts'
import { paneRects, viewRect } from '../../src/shared/geometry.ts'
import { hostOf } from '../../src/shared/url.ts'
import type { Account, AppState } from '../../src/shared/types.ts'
import { demoBridge } from './bridge.ts'

const locale = location.hash.includes('en') ? 'en' : 'fr'
const compact = window.innerWidth < 700
document.documentElement.style.colorScheme = 'light'
if (compact) document.documentElement.classList.add('compact')
window.multabs = demoBridge(locale, compact)

// French puts a space before ? ! : and », which must never start a line.
const say = (fr: string, en: string) => (locale === 'fr' ? fr.replace(/ ([?!:»])/g, '\u00a0$1') : en)

type Line = [who: string, color: string, time: string, text: string]
const chats: Record<string, { channels: string[]; lines: Line[] }> = {
  first: {
    channels: [say('général', 'general'), 'photos', 'vacances', 'recettes'],
    lines: [
      ['Sacha', '#8fb4f5', '17:20', say('J’ai trouvé un camping au bord du lac.', 'Found a campsite right by the lake.')],
      ['Inès', '#f0a46b', '17:22', say('Oh oui ! Il y a des douches ?', 'Oh yes! Does it have showers?')],
      ['Sacha', '#8fb4f5', '17:23', say('Chaudes, même. 14 € la nuit.', 'Hot ones, even. €14 a night.')],
      ['Malo', '#7cc6a0', '17:31', say('Vendu. Je réserve pour quatre.', 'Sold. Booking for four.')],
      ['Nour', '#d9a7e0', '17:48', say('Je peux amener le chien ?', 'Can I bring the dog?')],
      ['Sacha', '#8fb4f5', '17:50', say('Il est le premier invité.', 'He’s the first guest.')],
      ['Inès', '#f0a46b', '18:02', say('On part toujours samedi matin ?', 'Still leaving on Saturday morning?')],
      ['Malo', '#7cc6a0', '18:04', say('Oui, train de 8 h 12. J’ai les billets.', 'Yes, the 8:12 train. I have the tickets.')],
      ['Inès', '#f0a46b', '18:05', say('Parfait, je m’occupe du pique-nique.', 'Perfect, I’ll bring the picnic.')],
      ['Sacha', '#8fb4f5', '18:11', say('Il reste une place dans la tente ?', 'Any room left in the tent?')],
      ['Malo', '#7cc6a0', '18:12', say('Deux, même.', 'Two, even.')],
    ],
  },
  second: {
    channels: [say('lobby', 'lobby'), 'ranked', 'clips', say('entraînement', 'training')],
    lines: [
      ['Nilo', '#e0c36a', '20:12', say('Le clip d’hier a fait 400 vues.', 'Yesterday’s clip got 400 views.')],
      ['Vex', '#8fd0d8', '20:13', say('Celui où tu tombes du toit ?', 'The one where you fall off the roof?')],
      ['Nilo', '#e0c36a', '20:13', say('C’était calculé.', 'That was planned.')],
      ['Kero', '#e58fb1', '20:40', say('Entraînement demain 20 h, tout le monde est bon ?', 'Practice tomorrow at 8 pm, everyone good?')],
      ['Vex', '#8fd0d8', '20:41', say('Bon pour moi.', 'Works for me.')],
      ['Nilo', '#e0c36a', '20:55', say('Pareil, je ramène la nouvelle recrue.', 'Same, I’m bringing the new recruit.')],
      ['Kero', '#e58fb1', '21:30', say('Ranked dans 10 min, il manque un support.', 'Ranked in 10 min, we need a support.')],
      ['Vex', '#8fd0d8', '21:31', say('Je prends, je finis de manger.', 'I’m in, just finishing dinner.')],
      ['Nilo', '#e0c36a', '21:33', say('Quelqu’un a vu le patch ? Ils ont baissé le recul.', 'Seen the patch? They lowered the recoil.')],
      ['Kero', '#e58fb1', '21:34', say('Enfin.', 'Finally.')],
      ['Vex', '#8fd0d8', '21:40', say('Je suis là, on lance.', 'I’m here, let’s go.')],
    ],
  },
}

function Chat({ second }: { second: boolean }) {
  const { channels, lines } = chats[second ? 'second' : 'first']!
  return (
    <div className="pg chat">
      <ul>{channels.map((c, i) => <li key={c} className={i === 0 ? 'on' : ''}># {c}</li>)}</ul>
      <div className="feed">
        {lines.map(([who, color, time, text]) => (
          <div className="msg" key={time}><i style={{ background: color }}>{who[0]}</i><p><b>{who}</b> <small>{time}</small><br />{text}</p></div>
        ))}
        <div className="write">{say('Envoyer un message dans', 'Message')} #{channels[0]}</div>
      </div>
    </div>
  )
}

function Repo({ second }: { second: boolean }) {
  const rows: [string, string, string][] = second
    ? [['api/', say('Limite les requêtes par client', 'Rate limit requests per client'), say('il y a 2 h', '2 h ago')], ['web/', say('Corrige le menu mobile', 'Fix the mobile menu'), say('hier', 'yesterday')], ['infra/', say('Passe à Postgres 17', 'Move to Postgres 17'), say('lundi', 'Monday')], ['README.md', say('Ajoute les étapes de déploiement', 'Add deployment steps'), say('lundi', 'Monday')]]
    : [['posts/', say('Nouvel article sur le levain', 'New post about sourdough'), say('il y a 20 min', '20 min ago')], ['theme/', say('Marges plus larges', 'Wider margins'), say('dimanche', 'Sunday')], ['build.js', say('Génère le flux RSS', 'Generate the RSS feed'), say('12 déc.', 'Dec 12')], ['README.md', say('Première version', 'First version'), say('3 déc.', 'Dec 3')]]
  return (
    <div className="pg repo">
      <h3>{second ? say('équipe / boutique', 'team / shop') : say('moi / carnet', 'me / notebook')}</h3>
      <p className="branch"><b>main</b> {second ? say('3 pull requests ouvertes', '3 open pull requests') : say('1 ticket ouvert', '1 open issue')}</p>
      <div className="files">{rows.map(([file, note, when]) => <p key={file}><b>{file}</b><span>{note}</span><small>{when}</small></p>)}</div>
    </div>
  )
}

function Mail() {
  const rows: [string, string, string, boolean][] = [
    ['Camille Roy', say('Compte rendu de jeudi', 'Notes from Thursday'), '09:41', true],
    [say('Comptabilité', 'Accounting'), say('Facture de décembre à valider', 'December invoice to approve'), '09:12', true],
    ['Yanis B.', say('Re : maquettes de la page d’accueil', 'Re: homepage mock-ups'), say('hier', 'yesterday'), false],
    [say('Ressources humaines', 'People team'), say('Planning des congés', 'Holiday schedule'), say('hier', 'yesterday'), false],
    ['Camille Roy', say('Budget du premier trimestre', 'First quarter budget'), say('mar.', 'Tue'), false],
    ['Nour', say('Photos de la soirée', 'Photos from the party'), say('lun.', 'Mon'), false],
  ]
  return <div className="pg mail"><h3>{say('Boîte de réception', 'Inbox')}</h3>{rows.map(([from, subject, when, fresh]) => (
    <p key={subject} className={fresh ? 'fresh' : ''}><b>{from}</b><span>{subject}</span><small>{when}</small></p>))}</div>
}

const Other = ({ account }: { account: Account }) => (
  <div className="pg other">
    <SiteIcon siteId={account.siteId} url={account.url} size={64} />
    <h3>{siteById.get(account.siteId ?? '')?.name ?? hostOf(account.url)}</h3>
    <p>{say('Dans l’app, la vraie page s’ouvre ici, connectée au compte', 'In the app, the real page opens here, signed in as')} {say(`« ${account.name} »`, `“${account.name}”`)}.</p>
  </div>
)

/** Draws a sample page where the desktop app would place the website. */
function Pages() {
  const [state, setState] = useState<AppState | null>(null)
  const [, redraw] = useState(0)
  useEffect(() => {
    void window.multabs.getState().then(setState)
    const onResize = () => redraw((n) => n + 1)
    window.addEventListener('resize', onResize)
    const off = window.multabs.onState(setState)
    return () => {
      off()
      window.removeEventListener('resize', onResize)
    }
  }, [])
  if (!state || state.screen !== 'panes') return null
  const rects = paneRects(innerWidth, innerHeight, state.panes.length, state.ratio, state.settings.sidebarOpen)
  return rects.map((rect, index) => {
    const tab = state.tabs.find((t) => t.id === state.panes[index])
    const account = state.accounts.find((a) => a.id === tab?.accountId)
    if (!account) return null
    const r = viewRect(rect)
    const second = state.accounts.filter((a) => a.siteId === account.siteId).indexOf(account) === 1
    return (
      <div key={index} className="page" style={{ left: r.x, top: r.y, width: r.width, height: r.height }}
        onPointerDown={() => window.multabs.send({ type: 'pane.focus', index })}>
        {account.siteId === 'discord' ? <Chat second={second} /> : account.siteId === 'github' ? <Repo second={second} />
          : account.siteId === 'gmail' ? <Mail /> : <Other account={account} />}
      </div>
    )
  })
}

createRoot(document.getElementById('root')!).render(<><Root /><Pages /></>)
