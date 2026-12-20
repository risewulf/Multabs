//! Every word of the interface, in English and French.

use crate::catalog::Category;
use crate::settings::Language;

macro_rules! texts {
    ($($key:ident: $en:literal, $fr:literal;)*) => {
        #[derive(Debug)]
        pub struct Texts { $(pub $key: &'static str,)* }
        pub static EN: Texts = Texts { $($key: $en,)* };
        pub static FR: Texts = Texts { $($key: $fr,)* };
        #[cfg(test)]
        const ALL: &[(&str, &str, &str)] = &[$((stringify!($key), $en, $fr),)*];
    };
}

texts! {
    code: "en", "fr";
    browser: "Browser", "Navigateur";
    accounts: "Accounts", "Comptes";
    add_account: "Add an account", "Ajouter un compte";
    search_sites: "Search a site or type an address", "Cherche un site ou tape une adresse";
    use_address: "Use this address", "Utiliser cette adresse";
    any_site: "Any website works", "Tous les sites fonctionnent";
    no_site: "No site by that name", "Aucun site à ce nom";
    no_site_hint: "Type its full address instead, such as example.com.", "Tape plutôt son adresse complète, par exemple exemple.com.";
    all: "All", "Tout";
    social: "Social", "Réseaux";
    messaging: "Messaging", "Messagerie";
    mail: "Mail", "Mail";
    dev: "Developer", "Développement";
    ai: "AI", "IA";
    work: "Work", "Travail";
    video: "Video", "Vidéo";
    music: "Music", "Musique";
    games: "Games", "Jeux";
    shops: "Shopping and money", "Achats et argent";
    account_name: "Account name", "Nom du compte";
    account_name_hint: "Personal, Work, Gaming", "Perso, Travail, Gaming";
    color: "Colour", "Couleur";
    add_and_sign_in: "Add and sign in", "Ajouter et se connecter";
    save: "Save", "Enregistrer";
    cancel: "Cancel", "Annuler";
    done: "Done", "Terminé";
    edit_account: "Edit account", "Modifier le compte";
    remove: "Remove", "Supprimer";
    remove_account: "Remove account…", "Supprimer le compte…";
    remove_title: "Remove “{name}”?", "Supprimer « {name} » ?";
    remove_text: "This signs the account out of {site} in Multabs and deletes its data from this computer. The online account itself is not affected.", "Le compte sera déconnecté de {site} dans Multabs et ses données effacées de cet ordinateur. Le compte en ligne n’est pas touché.";
    back: "Back", "Précédent";
    forward: "Forward", "Suivant";
    reload: "Reload", "Recharger";
    new_tab: "New tab", "Nouvel onglet";
    close_tab: "Close tab", "Fermer l’onglet";
    tabs: "Tabs", "Onglets";
    unread: "{n} unread", "{n} non lus";
    panes1: "One pane", "Un panneau";
    panes2: "Two panes", "Deux panneaux";
    panes3: "Three panes", "Trois panneaux";
    panes4: "Four panes", "Quatre panneaux";
    toggle_names: "Show or hide names", "Afficher ou masquer les noms";
    choose_account: "Choose an account for this pane", "Choisis un compte pour ce panneau";
    close: "Close", "Fermer";
    minimise: "Minimise", "Réduire";
    zoom: "Zoom", "Agrandir";
    search_web: "Search the web or type an address", "Cherche sur le web ou tape une adresse";
    favourites: "Favourites", "Favoris";
    add_favourite: "Add to favourites", "Ajouter aux favoris";
    remove_favourite: "Remove from favourites", "Retirer des favoris";
    no_favourite: "Press the star on any page to keep it here.", "Clique sur l’étoile d’une page pour la garder ici.";
    recent: "Recent", "Récent";
    history: "History", "Historique";
    no_history: "The pages you open will be listed here.", "Les pages que tu ouvres s’afficheront ici.";
    clear_history: "Clear history", "Effacer l’historique";
    downloads: "Downloads", "Téléchargements";
    no_download: "Files you download will be listed here.", "Les fichiers que tu télécharges s’afficheront ici.";
    downloading: "Downloading", "En cours";
    downloaded: "Finished", "Terminé";
    download_failed: "Failed", "Échec";
    show_folder: "Show in folder", "Afficher dans le dossier";
    library: "Library", "Bibliothèque";
    go_to: "Go to an account, a page or a site", "Va à un compte, une page ou un site";
    go_to_short: "Go to", "Aller à";
    search_for: "Search for “{q}”", "Chercher « {q} »";
    open_address: "Open {q}", "Ouvrir {q}";
    notifications: "Notifications", "Notifications";
    no_notification: "Messages from all your accounts will be listed here.", "Les messages de tous tes comptes s’afficheront ici.";
    do_not_disturb: "Do not disturb", "Ne pas déranger";
    do_not_disturb_hint: "Notifications stay in the list, without popping up.", "Les notifications restent dans la liste, sans s’afficher à l’écran.";
    mute: "Mute sound", "Couper le son";
    unmute: "Unmute sound", "Remettre le son";
    quiet: "Turn notifications off", "Désactiver les notifications";
    unquiet: "Turn notifications on", "Activer les notifications";
    assistant: "Assistant", "Assistant";
    ask: "Ask a question", "Pose une question";
    ask_page: "Include the page", "Joindre la page";
    ask_page_hint: "Sends the text of the page in front to {name} with your question.", "Envoie le texte de la page affichée à {name} avec ta question.";
    send: "Send", "Envoyer";
    stop: "Stop", "Arrêter";
    new_chat: "New conversation", "Nouvelle conversation";
    assistant_empty: "Ask anything, or include the page to have it summarised or explained.", "Pose n’importe quelle question, ou joins la page pour la faire résumer ou expliquer.";
    assistant_setup: "Choose a model and, if needed, add your key in the settings.", "Choisis un modèle et, s’il le faut, ajoute ta clé dans les réglages.";
    assistant_source: "Assistant", "Assistant IA";
    assistant_account: "With your account", "Avec ton compte";
    assistant_account_hint: "The real website opens in the side panel. You sign in once, and it stays signed in.", "Le vrai site s’ouvre dans le panneau. Tu te connectes une fois, et ça reste connecté.";
    assistant_direct: "On your computer, or with a key", "Sur ton ordinateur, ou avec une clé";
    assistant_direct_hint: "Ollama is free and runs on your computer. The others use a paid key from their website.", "Ollama est gratuit et tourne sur ton ordinateur. Les autres utilisent une clé payante de leur site.";
    copy_page: "Copy the page", "Copier la page";
    copy_page_hint: "Copies the text of the page in front, to paste in the conversation.", "Copie le texte de la page affichée, à coller dans la conversation.";
    page_copied: "Copied, now paste it", "Copié, colle-le";
    api_key: "Key", "Clé";
    api_key_hint: "Kept in your system’s password store, never in a file.", "Gardée dans le coffre à mots de passe du système, jamais dans un fichier.";
    api_key_saved: "Saved. Type a new one to replace it.", "Enregistrée. Tape-en une autre pour la remplacer.";
    model: "Model", "Modèle";
    model_hint: "Name of the model to use", "Nom du modèle à utiliser";
    error_key: "The key was refused. Check it in the settings.", "La clé est refusée. Vérifie-la dans les réglages.";
    error_limit: "Too many questions for now, or no credit left. Try again later.", "Trop de questions pour l’instant, ou plus de crédit. Réessaie plus tard.";
    error_model: "This model does not exist or your key cannot use it.", "Ce modèle n’existe pas, ou ta clé ne peut pas l’utiliser.";
    error_offline: "{name} did not answer. Check your connection.", "{name} ne répond pas. Vérifie ta connexion.";
    error_ollama: "Ollama is not running. Install it from ollama.com, then start it.", "Ollama n’est pas lancé. Installe-le depuis ollama.com, puis démarre-le.";
    error_refused: "{name} chose not to answer this question.", "{name} a choisi de ne pas répondre à cette question.";
    error_cut: "The answer was cut short because it was too long.", "La réponse a été coupée parce qu’elle était trop longue.";
    groups: "Groups", "Groupes";
    new_group: "New group", "Nouveau groupe";
    edit_group: "Edit group", "Modifier le groupe";
    group_hint: "One click opens these accounts side by side. Choose up to four.", "Un clic ouvre ces comptes côte à côte. Choisis-en jusqu’à quatre.";
    group_name: "Group name", "Nom du groupe";
    group_name_hint: "Gaming, Work", "Gaming, Boulot";
    remove_group: "Remove group", "Supprimer le groupe";
    page_stopped: "This page stopped working", "Cette page a cessé de fonctionner";
    mini: "Mini window", "Mini-fenêtre";
    mini_back: "Bring it back here", "La ramener ici";
    in_mini: "This page is in the mini window", "Cette page est dans la mini-fenêtre";
    blocker: "Block ads and trackers", "Bloquer les pubs et le pistage";
    blocker_hint: "Uses EasyList and Liste FR. The shield next to the address turns it off for one site.", "Utilise EasyList et Liste FR. Le bouclier près de l’adresse le coupe pour un site.";
    ads_blocked: "Ads are blocked here. Click to allow them on this site.", "Les pubs sont bloquées ici. Clique pour les autoriser sur ce site.";
    ads_allowed: "Ads are allowed here. Click to block them again.", "Les pubs sont autorisées ici. Clique pour les bloquer à nouveau.";
    backup: "Backup", "Sauvegarde";
    backup_row: "Find your accounts on another computer", "Retrouver tes comptes sur un autre ordinateur";
    backup_hint: "Saves your accounts, spaces, groups, favourites and settings to a file. Not your sign-ins: you sign in again over there.", "Enregistre tes comptes, espaces, groupes, favoris et réglages dans un fichier. Pas tes connexions : tu te reconnectes là-bas.";
    backup_save: "Save to a file", "Enregistrer un fichier";
    backup_open: "Open a backup", "Ouvrir une sauvegarde";
    backup_saved: "Backup saved.", "Sauvegarde enregistrée.";
    backup_restored: "Backup restored. Accounts added: {n}.", "Sauvegarde restaurée. Comptes ajoutés : {n}.";
    backup_failed: "This file could not be used.", "Ce fichier n’a pas pu être utilisé.";
    spaces: "Spaces", "Espaces";
    everything: "All", "Tout";
    new_space: "New space", "Nouvel espace";
    edit_space: "Edit space", "Modifier l’espace";
    remove_space: "Remove space", "Supprimer l’espace";
    space_name: "Space name", "Nom de l’espace";
    space_name_hint: "Personal, Work, Games", "Perso, Travail, Jeux";
    space_hint: "In a space, you only see its accounts and their tabs. An account can be in several.", "Dans un espace, tu ne vois que ses comptes et leurs onglets. Un compte peut être dans plusieurs.";
    space_empty: "No account in this space yet", "Aucun compte dans cet espace";
    pin: "Pin tab", "Épingler l’onglet";
    unpin: "Unpin tab", "Détacher l’onglet";
    open_with: "Open this page with", "Ouvrir cette page avec";
    reopen: "Reopen closed tab", "Rouvrir l’onglet fermé";
    open_tab: "Open tab", "Onglet ouvert";
    zoom_reset: "Back to normal size", "Remettre à la taille normale";
    find: "Find in the page", "Chercher dans la page";
    find_none: "Not found", "Introuvable";
    next: "Next", "Suivant";
    previous: "Previous", "Précédent";
    today: "Today", "Aujourd’hui";
    yesterday: "Yesterday", "Hier";
    this_week: "This week", "Cette semaine";
    earlier: "Earlier", "Plus tôt";
    search_history: "Search the history", "Chercher dans l’historique";
    forget: "Forget this page", "Oublier cette page";
    nothing_found: "Nothing found.", "Rien trouvé.";
    translate: "Translate the page", "Traduire la page";
    translate_hint: "Translates the page with {name}. Its text is sent there.", "Traduit la page avec {name}. Son texte lui est envoyé.";
    translate_google: "Translates the page with Google Translate, in a new tab", "Traduit la page avec Google Traduction, dans un nouvel onglet";
    translating: "Translating {n} %", "Traduction {n} %";
    translate_undo: "Show the original", "Afficher l’original";
    translate_failed: "The translation stopped. Click to try again.", "La traduction s’est arrêtée. Clique pour réessayer.";
    lock: "Lock", "Verrouiller";
    locked: "Multabs is locked", "Multabs est verrouillé";
    secret: "Code", "Code";
    unlock: "Unlock", "Déverrouiller";
    wrong_code: "That is not the code.", "Ce n’est pas le bon code.";
    too_many: "Too many tries. Wait a little, then try again.", "Trop d’essais. Attends un peu, puis réessaie.";
    forgot_code: "Forgot your code?", "Code oublié ?";
    forgot_title: "Start again from zero?", "Repartir de zéro ?";
    forgot_text: "There is no way to find the code. You can erase everything in Multabs: accounts, sign-ins, favourites and history. Your online accounts are not affected, and a backup file brings the list back.", "Impossible de retrouver le code. Tu peux tout effacer dans Multabs : comptes, connexions, favoris et historique. Tes comptes en ligne ne sont pas touchés, et un fichier de sauvegarde ramène la liste.";
    forgot_erase: "Erase everything", "Tout effacer";
    lock_row: "Lock Multabs with a code", "Verrouiller Multabs avec un code";
    lock_hint: "Hides everything from someone who uses your computer. It does not encrypt your files.", "Cache tout à quelqu’un qui utilise ton ordinateur. Ça ne chiffre pas tes fichiers.";
    lock_new: "New code, 4 characters or more", "Nouveau code, 4 caractères minimum";
    lock_on: "Turn on", "Activer";
    lock_change: "Change the code", "Changer le code";
    lock_off: "Turn off", "Désactiver";
    lock_now: "Lock now", "Verrouiller maintenant";
    lock_current: "Current code", "Code actuel";
    lock_after: "Lock when nobody touches it", "Verrouiller sans activité";
    lock_after_hint: "It always asks for the code when it opens. Not while a video fills the screen.", "Le code est toujours demandé à l’ouverture. Pas pendant une vidéo en plein écran.";
    lock_saved: "Code saved.", "Code enregistré.";
    lock_removed: "Lock turned off.", "Verrouillage désactivé.";
    new_message: "New message", "Nouveau message";
    quiet_hours: "Quiet hours", "Horaires de silence";
    quiet_hours_hint: "Every day, notifications stay in the list between these two times.", "Chaque jour, les notifications restent dans la liste entre ces deux heures.";
    quiet_now: "Quiet hours: notifications stay in this list until {time}.", "Horaires de silence : les notifications restent dans cette liste jusqu’à {time}.";
    from: "From", "De";
    to: "to", "à";
    look: "Look", "Apparence";
    accent: "Colour of the app", "Couleur de l’appli";
    accent_own: "Your own colour", "Ta couleur";
    tint: "Colour the whole window", "Colorer toute la fenêtre";
    backdrop: "Background", "Image de fond";
    backdrop_none: "None", "Aucune";
    backdrop_dunes: "Dunes", "Dunes";
    backdrop_waves: "Waves", "Vagues";
    backdrop_night: "Night", "Nuit";
    backdrop_leaves: "Leaves", "Feuilles";
    backdrop_own: "Choose a picture", "Choisir une image";
    backdrop_failed: "This picture could not be used. Try a JPEG, PNG or WebP file under 25 MB.", "Cette image n’a pas pu être utilisée. Essaie un fichier JPEG, PNG ou WebP de moins de 25 Mo.";
    extensions: "Extensions", "Extensions";
    extensions_hint: "Add one from the Chrome Web Store. It works in all your accounts and can read their pages, so only add those you trust.", "Ajoute-en une depuis le Chrome Web Store. Elle marche dans tous tes comptes et peut lire leurs pages, alors n’ajoute que celles en qui tu as confiance.";
    extension_link: "Link of the extension on the Chrome Web Store", "Lien de l’extension sur le Chrome Web Store";
    extension_add: "Add", "Ajouter";
    extension_adding: "Adding…", "Ajout…";
    extension_added: "{name} is ready. Reload the pages that are open to use it there.", "{name} est prête. Recharge les pages ouvertes pour l’utiliser dessus.";
    extension_failed: "This extension could not be added. Check the link and your connection.", "Cette extension n’a pas pu être ajoutée. Vérifie le lien et ta connexion.";
    extension_removed: "Extension removed.", "Extension supprimée.";
    extension_open: "Open {name}", "Ouvrir {name}";
    open: "Open", "Ouvrir";
    store: "Open the store", "Ouvrir le store";
    security: "Security", "Sécurité";
    ask_all: "All panes", "Tous les panneaux";
    ask_all_hint: "Sends the text of every pane on screen to {name}, to compare or bring them together.", "Envoie le texte de tous les panneaux affichés à {name}, pour les comparer ou les réunir.";
    selection_in: "Selection in {title}", "Sélection dans {title}";
    quick_summary: "Summarise", "Résumer";
    quick_explain: "Explain", "Expliquer";
    quick_todo: "What to do", "À faire";
    quick_reply: "Write a reply", "Écrire une réponse";
    ask_summary: "Summarise this page in a few short points.", "Résume cette page en quelques points courts.";
    ask_explain: "Explain this page simply, as to someone who knows nothing about it.", "Explique cette page simplement, comme à quelqu’un qui n’y connaît rien.";
    ask_todo: "List what I have to do or decide on this page, with the dates.", "Liste ce que je dois faire ou décider sur cette page, avec les dates.";
    ask_reply: "Write a reply to the last message on this page, in its language and in the same tone. Give only the reply.", "Écris une réponse au dernier message de cette page, dans sa langue et sur le même ton. Donne seulement la réponse.";
    put_in_chat: "Puts the question and the text of the page in the conversation. You read it, then you send it.", "Met la question et le texte de la page dans la conversation. Tu relis, puis tu envoies.";
    put_done: "Ready, check it and send", "C’est prêt, relis et envoie";
    copy: "Copy", "Copier";
    copied: "Copied", "Copié";
    insert: "Put in the page", "Mettre dans la page";
    inserted: "Done", "C’est fait";
    again: "Try again", "Réessayer";
    chats: "Conversations", "Conversations";
    no_chat: "Your conversations will be kept here, on this computer.", "Tes conversations seront gardées ici, sur cet ordinateur.";
    forget_chat: "Delete this conversation", "Supprimer cette conversation";
    ask_assistant: "Ask {name}: “{q}”", "Demander à {name} : « {q} »";
    welcome: "Welcome to Multabs", "Bienvenue dans Multabs";
    welcome_hint: "Pick the sites you use. Click twice for two accounts.", "Choisis les sites que tu utilises. Clique deux fois pour deux comptes.";
    welcome_names: "Give each account a name", "Donne un nom à chaque compte";
    welcome_names_hint: "You sign in on the real site afterwards. The name helps you tell them apart.", "Tu te connecteras ensuite sur le vrai site. Le nom t’aide à les reconnaître.";
    welcome_extras: "Two last things", "Deux dernières choses";
    welcome_open: "Open my accounts", "Ouvrir mes comptes";
    welcome_other: "Another site", "Un autre site";
    welcome_back: "Your accounts from {name}", "Tes comptes de {name}";
    welcome_back_hint: "A backup is in {place}. You sign in again on each site.", "Une sauvegarde est dans {place}. Tu te reconnecteras sur chaque site.";
    welcome_restore: "Bring them back", "Les retrouver";
    continue_: "Continue", "Continuer";
    one_less: "One less", "Un de moins";
    name_me: "Personal", "Perso";
    name_work: "Work", "Boulot";
    name_games: "Gaming", "Gaming";
    import: "Bring your bookmarks", "Importer tes favoris";
    import_hint: "They are added to your favourites, with their folders. Your browser is not changed.", "Ils s’ajoutent à tes favoris, avec leurs dossiers. Ton navigateur n’est pas modifié.";
    import_file: "From a file", "Depuis un fichier";
    imported: "Favourites added: {n}.", "Favoris ajoutés : {n}.";
    import_none: "No new bookmark was found there.", "Aucun nouveau favori trouvé.";
    search_favourites: "Search the favourites", "Chercher dans les favoris";
    shortcut: "Show or hide Multabs from anywhere", "Afficher ou cacher Multabs de partout";
    shortcut_hint: "Works in every app, and in most games.", "Marche dans toutes les applis, et dans la plupart des jeux.";
    shortcut_press: "Press the keys you want", "Appuie sur les touches voulues";
    shortcut_off: "Turn off", "Désactiver";
    shortcut_on: "Use {keys}", "Utiliser {keys}";
    shortcut_taken: "Another app already uses these keys. Try others.", "Une autre appli utilise déjà ces touches. Essaie-en d’autres.";
    shortcut_odd: "Use Ctrl or Alt with a letter, a digit or the space bar, or a key such as F9.", "Utilise Ctrl ou Alt avec une lettre, un chiffre ou la barre d’espace, ou une touche comme F9.";
    passwords: "Offer to remember passwords", "Proposer de retenir les mots de passe";
    passwords_hint: "Each account has its own. The engine of Windows keeps them on this computer, encrypted.", "Chaque compte a les siens. Le moteur de Windows les garde sur cet ordinateur, chiffrés.";
    passwords_forget: "Forget them all", "Tous les oublier";
    passwords_forgotten: "The remembered passwords are erased.", "Les mots de passe retenus sont effacés.";
    keep_backup: "Automatic backup", "Sauvegarde automatique";
    keep_backup_hint: "Keeps the same file up to date in a folder that follows you, such as OneDrive or Google Drive.", "Garde ce même fichier à jour dans un dossier qui te suit, comme OneDrive ou Google Drive.";
    keep_backup_in: "Kept up to date in {folder}.", "Gardée à jour dans {folder}.";
    keep_backup_lost: "{folder} cannot be reached for now. Multabs will try again.", "{folder} est inaccessible pour l’instant. Multabs réessaiera.";
    choose_folder: "Choose a folder", "Choisir un dossier";
    capture: "Take a picture of the page", "Capturer la page";
    capture_whole: "Take a picture of the whole page", "Capturer toute la page";
    capture_ask: "Ask the assistant", "Demander à l’assistant";
    capture_failed: "The picture could not be taken.", "La capture n’a pas marché.";
    capture_saved: "Saved.", "Enregistrée.";
    picture_with: "Picture attached", "Image jointe";
    picture_drop: "Remove the picture", "Retirer l’image";
    ask_picture: "What does this picture show?", "Que montre cette image ?";
    picture_put: "The picture is copied, paste it in the conversation", "L’image est copiée, colle-la dans la conversation";
    reply: "Reply", "Répondre";
    reply_in: "Reply in {name}", "Répondre dans {name}";
    settings: "Settings", "Réglages";
    general: "General", "Général";
    appearance: "Appearance", "Apparence";
    automatic: "Automatic", "Automatique";
    light: "Light", "Clair";
    dark: "Dark", "Sombre";
    language: "Language", "Langue";
    engine: "Search engine", "Moteur de recherche";
    sleep: "Put hidden tabs to sleep", "Mettre en veille les onglets cachés";
    sleep_hint: "Frees memory. A sleeping tab stops sending notifications until you open it again.", "Libère de la mémoire. Un onglet en veille n’envoie plus de notifications tant que tu ne le rouvres pas.";
    never: "Never", "Jamais";
    start_with_system: "Open when the computer starts", "Ouvrir au démarrage de l’ordinateur";
    background: "Keep running when the window is closed", "Rester ouvert quand la fenêtre est fermée";
    background_hint: "Multabs stays near the clock and keeps notifying you.", "Multabs reste près de l’horloge et continue de te prévenir.";
    keep_history: "Remember the pages you open", "Retenir les pages que tu ouvres";
    yes: "On", "Oui";
    no: "Off", "Non";
    privacy: "Where your accounts live", "Où sont tes comptes";
    privacy_text: "You sign in on the real website. Cookies and sessions stay on this computer, and Multabs has no server to send them to.", "Tu te connectes sur le vrai site. Les cookies et les sessions restent sur cet ordinateur, et Multabs n’a aucun serveur où les envoyer.";
    updates: "Updates", "Mises à jour";
    updates_auto: "Look for new versions", "Chercher les nouvelles versions";
    updates_hint: "Multabs asks GitHub a few times a day. Nothing is installed without your click.", "Multabs demande à GitHub quelques fois par jour. Rien ne s’installe sans ton clic.";
    update_look: "Look now", "Chercher maintenant";
    update_none: "Multabs is up to date.", "Multabs est à jour.";
    update_unreachable: "GitHub did not answer. Try again later.", "GitHub ne répond pas. Réessaie plus tard.";
    update_to: "Update to {v}", "Passer à la {v}";
    update_hint: "Multabs closes, updates and opens again. You stay signed in.", "Multabs se ferme, se met à jour et se rouvre. Tu restes connecté.";
    update_progress: "Downloading {n} %", "Téléchargement {n} %";
    update_failed: "Failed, try again", "Échec, réessayer";
    version: "Version", "Version";
    quit: "Quit", "Quitter";
    show_window: "Show Multabs", "Afficher Multabs";
}

impl Texts {
    pub fn category(&self, category: Category) -> &'static str {
        match category {
            Category::Social => self.social,
            Category::Messaging => self.messaging,
            Category::Mail => self.mail,
            Category::Dev => self.dev,
            Category::Ai => self.ai,
            Category::Work => self.work,
            Category::Video => self.video,
            Category::Music => self.music,
            Category::Games => self.games,
            Category::Shops => self.shops,
        }
    }

    /// The language to use, given the choice in the settings and the system's own ("fr-FR").
    pub fn pick(language: Language, system: &str) -> &'static Self {
        match language {
            Language::En => &EN,
            Language::Fr => &FR,
            Language::System if system.to_lowercase().starts_with("fr") => &FR,
            Language::System => &EN,
        }
    }
}

/// Puts a value in a text: `fill(t.unread, "n", 3)`.
pub fn fill(text: &str, name: &str, value: impl std::fmt::Display) -> String {
    text.replace(&format!("{{{name}}}"), &value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(text: &str) -> Vec<&str> {
        let mut holes: Vec<_> = text.split('{').skip(1).filter_map(|s| s.split('}').next()).collect();
        holes.sort_unstable();
        holes
    }

    #[test]
    fn both_languages_expect_the_same_values() {
        for (key, en, fr) in ALL {
            assert!(!en.is_empty() && !fr.is_empty(), "{key}");
            assert_eq!(holes(en), holes(fr), "{key}");
        }
    }

    #[test]
    fn the_language_follows_the_system_unless_chosen() {
        assert_eq!(Texts::pick(Language::System, "fr-CA").code, "fr");
        assert_eq!(Texts::pick(Language::System, "de-DE").code, "en");
        assert_eq!(Texts::pick(Language::En, "fr-FR").code, "en");
        assert_eq!(fill(FR.unread, "n", 3), "3 non lus");
    }
}
