import type { Category } from '../app/shared/catalog.ts'

type Words = {
  text: Record<
    | 'lang' | 'home' | 'title' | 'description' | 'navSessions' | 'navSites' | 'navQuestions' | 'otherHref' | 'otherLang' | 'otherName'
    | 'demoTitle' | 'lead' | 'download' | 'platesLabel' | 'plateTitle' | 'plateText' | 'cellDownload' | 'cellCode'
    | 'featuresTitle' | 'featuresHint' | 'listTitle' | 'listOwn' | 'listOwnNote' | 'faqTitle' | 'ctaNote' | 'ctaWord'
    | 'footTitle' | 'footButton' | 'footReleases' | 'footIssues' | 'legal' | 'marks',
    string
  >
  andMore: string
  plates: { tab: string; image: string; alt: string }[]
  features: { name: string; items: [string, string][]; sum: string }[]
  list: [Category, string][]
  faq: [string, string][]
}

const fr: Words = {
  text: {
    lang: 'fr', home: '',
    title: 'Multabs : tous tes comptes dans une seule fenêtre',
    description: 'Une app gratuite et open source pour garder plusieurs comptes Discord, GitHub, Gmail ou de n’importe quel site ouverts en même temps.',
    navSessions: 'Sessions', navSites: 'Sites', navQuestions: 'Questions',
    otherHref: 'en/', otherLang: 'en', otherName: 'English',
    demoTitle: 'L’interface de Multabs, à essayer ici',
    lead: 'Tous tes comptes ouverts en même temps, dans une seule fenêtre. Essaie-la juste au-dessus.',
    download: 'Télécharger',
    platesLabel: 'Nombre de panneaux',
    plateTitle: 'Deux Discord, zéro déconnexion',
    plateText: 'Chaque compte a ses propres cookies, comme s’il avait son ordinateur à lui. Tu ouvres le perso et le gaming côte à côte, et aucun ne voit l’autre.',
    cellDownload: 'Télécharger l’app', cellCode: 'Lire le code',
    featuresTitle: 'Ce que fait l’app',
    featuresHint: 'Passe sur une ligne pour en savoir plus.',
    listTitle: '{count} sites déjà prêts, et tous les autres',
    listOwn: 'Le tien', listOwnNote: 'tape son adresse, c’est tout',
    faqTitle: 'Bonnes questions',
    ctaNote: 'Windows, macOS et Linux. Gratuit, sans compte à créer.',
    ctaWord: 'Installe',
    footTitle: 'Le code est ouvert à tous',
    footButton: 'Voir sur GitHub',
    footReleases: 'Versions', footIssues: 'Signaler un problème',
    legal: 'Multabs, licence MIT',
    marks: 'Les noms et logos cités appartiennent à leurs propriétaires, sans lien avec Multabs.',
  },
  andMore: 'et {n} autres',
  plates: [
    { tab: 'Deux', image: '/plate-2.webp', alt: 'Multabs avec deux comptes Discord ouverts côte à côte' },
    { tab: 'Trois', image: '/plate-3.webp', alt: 'Multabs avec trois panneaux : deux comptes Discord et une boîte mail' },
    { tab: 'Quatre', image: '/plate-4.webp', alt: 'Multabs avec quatre panneaux : Discord, GitHub et une boîte mail' },
    { tab: 'Catalogue', image: '/plate-add.webp', alt: 'Le catalogue de sites de Multabs' },
  ],
  features: [
    {
      name: 'Comptes', sum: 'Autant de comptes que tu veux, sur autant de sites que tu veux.',
      items: [
        ['Prêt en une minute', 'Coche tes sites, nomme tes comptes, importe les favoris de ton navigateur.'],
        ['Sessions séparées', 'Cookies, stockage et cache sont isolés pour chaque compte.'],
        ['Connexion gardée', 'Tu fermes l’app, tu la rouvres, tout est encore connecté.'],
        ['Couleur par compte', 'Une pastille te dit d’un coup d’œil quel compte tu regardes.'],
        ['Espaces', 'Perso, boulot, jeux : chaque espace ne montre que ses comptes et ses onglets.'],
        ['Fenêtres de connexion', '« Continuer avec Google » et les autres s’ouvrent dans la session du bon compte.'],
        ['Notifications claires', 'Chacune dit de quel compte elle vient. Réponds sans quitter ton jeu, ou choisis des heures de silence.'],
        ['Suppression nette', 'Supprimer un compte efface ses données de ton ordinateur.'],
      ],
    },
    {
      name: 'Fenêtre', sum: 'Des onglets comme sur Mac, et jusqu’à quatre sites à l’écran.',
      items: [
        ['Jusqu’à quatre panneaux', 'Un, deux, trois ou quatre sites visibles en même temps.'],
        ['Un vrai navigateur', 'Recherche, favoris, historique, onglets épinglés, et les extensions de Chrome sous Windows.'],
        ['Un assistant IA', 'Claude, ChatGPT, Gemini ou Le Chat dans un panneau. Il résume la page et t’aide à répondre.'],
        ['Pages traduites', 'Sur place avec Ollama ou ta clé, ou dans un onglet avec Google Traduction.'],
        ['Messages non lus', 'Le nombre s’affiche sur l’onglet et dans la barre de côté.'],
        ['À tes couleurs', 'Ta couleur, ton image de fond, en clair ou en sombre.'],
        ['Toujours à portée', 'Deux ou trois touches affichent Multabs de partout. Ctrl+K va à n’importe quel compte.'],
      ],
    },
    {
      name: 'Vie privée', sum: 'Tes comptes restent sur ton ordinateur, et tu peux le vérifier dans le code.',
      items: [
        ['Aucun serveur', 'Multabs n’a nulle part où envoyer tes données.'],
        ['Vraies pages de connexion', 'Tu te connectes sur le site lui-même. Windows peut retenir tes mots de passe, si tu veux.'],
        ['Verrouillage', 'Un code à l’ouverture, et quand tu t’éloignes.'],
        ['Permissions demandées', 'Caméra, micro et position : tu réponds une fois par compte.'],
        ['Sessions chiffrées', 'Tes connexions sont chiffrées sur ton ordinateur.'],
        ['Mise en veille', 'Les onglets cachés peuvent dormir pour libérer la mémoire.'],
        ['Code ouvert', 'Licence MIT. Lis-le, modifie-le, compile-le.'],
      ],
    },
  ],
  list: [['social', 'Réseaux'], ['messaging', 'Messages'], ['mail', 'Mails'], ['dev', 'Code'], ['games', 'Jeux'], ['music', 'Musique']],
  faq: [
    ['Où vont mes mots de passe ?', 'Directement au site, sur sa vraie page de connexion. Multabs garde la session sur ton ordinateur, comme le fait un navigateur. Sous Windows, il te propose aussi de retenir le mot de passe : il reste chiffré sur ton ordinateur, et tu peux refuser.'],
    ['J’ai le droit d’avoir plusieurs comptes ?', 'Ça dépend du site. Beaucoup l’acceptent, certains le limitent. Multabs ne contourne aucune règle : il remplace juste les profils de navigateur.'],
    ['Pourquoi pas un simple site ?', 'Parce que Discord, GitHub et les autres refusent de s’afficher dans une page tierce. Une app peut ouvrir chaque site pour de vrai.'],
    ['Ça prend beaucoup de mémoire ?', 'L’app est écrite en Rust et utilise le moteur web de ton système, donc elle ajoute peu. Les onglets restent endormis au démarrage, et tu peux mettre en veille ceux que tu ne regardes pas.'],
    ['Mon ordinateur affiche un avertissement ?', 'C’est normal pour l’instant : l’app n’est pas encore signée auprès de Microsoft et d’Apple. Le code est public si tu préfères la compiler toi-même.'],
  ],
}

const en: Words = {
  text: {
    lang: 'en', home: 'en/',
    title: 'Multabs: all your accounts in one window',
    description: 'A free, open source app that keeps several Discord, GitHub, Gmail or any other accounts open at the same time.',
    navSessions: 'Sessions', navSites: 'Sites', navQuestions: 'Questions',
    otherHref: '', otherLang: 'fr', otherName: 'Français',
    demoTitle: 'The Multabs interface, ready to try',
    lead: 'All your accounts open at once, in a single window. Try it right here, just above.',
    download: 'Download',
    platesLabel: 'Number of panes',
    plateTitle: 'Two Discords, zero sign-outs',
    plateText: 'Each account has its own cookies, as if it had a computer to itself. Open personal and gaming side by side, and neither one sees the other.',
    cellDownload: 'Download the app', cellCode: 'Read the code',
    featuresTitle: 'What the app does',
    featuresHint: 'Point at a line to learn more.',
    listTitle: '{count} sites ready to go, and all the others',
    listOwn: 'Yours', listOwnNote: 'type its address, that’s all',
    faqTitle: 'Good questions',
    ctaNote: 'Windows, macOS and Linux. Free, with no account to create.',
    ctaWord: 'Install',
    footTitle: 'The code is open to everyone',
    footButton: 'See it on GitHub',
    footReleases: 'Releases', footIssues: 'Report a problem',
    legal: 'Multabs, MIT licence',
    marks: 'Names and logos belong to their owners, who are not affiliated with Multabs.',
  },
  andMore: 'and {n} more',
  plates: [
    { tab: 'Two', image: '/plate-2.webp', alt: 'Multabs with two Discord accounts open side by side' },
    { tab: 'Three', image: '/plate-3.webp', alt: 'Multabs with three panes: two Discord accounts and an inbox' },
    { tab: 'Four', image: '/plate-4.webp', alt: 'Multabs with four panes: Discord, GitHub and an inbox' },
    { tab: 'Catalogue', image: '/plate-add.webp', alt: 'The Multabs site catalogue' },
  ],
  features: [
    {
      name: 'Accounts', sum: 'As many accounts as you like, on as many sites as you like.',
      items: [
        ['Ready in a minute', 'Tick your sites, name your accounts, bring the bookmarks of your browser.'],
        ['Separate sessions', 'Cookies, storage and cache are isolated for every account.'],
        ['Stays signed in', 'Close the app, open it again, everything is still connected.'],
        ['A colour per account', 'One dot tells you at a glance which account you are looking at.'],
        ['Spaces', 'Personal, work, games: each space only shows its own accounts and tabs.'],
        ['Sign-in windows', '“Continue with Google” and the rest open in the right account’s session.'],
        ['Clear notifications', 'Each one says which account it is for. Reply without leaving your game, or pick quiet hours.'],
        ['Clean removal', 'Removing an account deletes its data from your computer.'],
      ],
    },
    {
      name: 'Window', sum: 'Mac-style tabs, and up to four sites on screen.',
      items: [
        ['Up to four panes', 'One, two, three or four sites visible at the same time.'],
        ['A real browser', 'Search, favourites, history, pinned tabs, and Chrome extensions on Windows.'],
        ['An AI assistant', 'Claude, ChatGPT, Gemini or Le Chat in a side panel. It sums up the page and helps you reply.'],
        ['Translated pages', 'In place with Ollama or your own key, or in a tab with Google Translate.'],
        ['Unread messages', 'The count shows on the tab and in the sidebar.'],
        ['Your colours', 'Your colour, your background picture, light or dark.'],
        ['Always at hand', 'Two or three keys show Multabs from anywhere. Ctrl+K goes to any account.'],
      ],
    },
    {
      name: 'Privacy', sum: 'Your accounts stay on your computer, and you can check that in the code.',
      items: [
        ['No server', 'Multabs has nowhere to send your data.'],
        ['Real sign-in pages', 'You sign in on the site itself. Windows can remember your passwords, if you like.'],
        ['A lock', 'A code when the app opens, and when you walk away.'],
        ['Permissions asked', 'Camera, microphone and location: you answer once per account.'],
        ['Encrypted sessions', 'Your sign-ins are encrypted on your computer.'],
        ['Sleeping tabs', 'Hidden tabs can sleep to free memory.'],
        ['Open code', 'MIT licence. Read it, change it, build it.'],
      ],
    },
  ],
  list: [['social', 'Social'], ['messaging', 'Messages'], ['mail', 'Mail'], ['dev', 'Code'], ['games', 'Games'], ['music', 'Music']],
  faq: [
    ['Where do my passwords go?', 'Straight to the site, on its real sign-in page. Multabs keeps the session on your computer, the way a browser does. On Windows it also offers to remember the password: it stays encrypted on your computer, and you can say no.'],
    ['Am I allowed several accounts?', 'That depends on the site. Many accept it, some limit it. Multabs gets around no rules: it simply replaces browser profiles.'],
    ['Why not just a website?', 'Because Discord, GitHub and others refuse to appear inside another page. An app can open each site for real.'],
    ['Does it use a lot of memory?', 'The app is written in Rust and uses your system’s own web engine, so it adds little. Tabs stay asleep at launch, and you can let the ones you are not looking at sleep too.'],
    ['Does my computer show a warning?', 'That is expected for now: the app is not signed with Microsoft and Apple yet. The code is public if you would rather build it yourself.'],
  ],
}

export const words = { fr, en }
