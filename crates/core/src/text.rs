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
    remove_title: "Remove “{name}”?", "Supprimer « {name} » ?";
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
    search_for: "Search for “{q}”", "Chercher « {q} »";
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
    backup_hint: "Saves your accounts, groups, favourites and settings to a file. Not your sign-ins: you sign in again over there.", "Enregistre tes comptes, groupes, favoris et réglages dans un fichier. Pas tes connexions : tu te reconnectes là-bas.";
    backup_save: "Save to a file", "Enregistrer un fichier";
    backup_open: "Open a backup", "Ouvrir une sauvegarde";
    backup_saved: "Backup saved.", "Sauvegarde enregistrée.";
    backup_restored: "Backup restored. Accounts added: {n}.", "Sauvegarde restaurée. Comptes ajoutés : {n}.";
    backup_failed: "This file could not be used.", "Ce fichier n’a pas pu être utilisé.";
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
    update_progress: "Downloading {n} %", "Téléchargement {n} %";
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
