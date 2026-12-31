# Lanceur

Tous les programmes de l'ordinateur dans une seule fenêtre, pour Windows 10 et 11. C'est une petite application à part, qui n'a pas besoin de Multabs.

- **Tout au même endroit.** Lanceur trouve seul les programmes du menu Démarrer, du Bureau et des Téléchargements, jeux Steam et Epic compris s'ils y ont un raccourci. Un programme et ses raccourcis ne comptent qu'une fois.
- **Vos dossiers aussi.** *Ajouter un dossier* prend tous les programmes qu'il contient, par exemple `D:\Jeux`. On peut aussi glisser un .exe ou un dossier dans la fenêtre.
- **Rien n'est déplacé ni supprimé.** Lanceur retient seulement où sont les fichiers.
- **Trié.** Jeux, favoris, récents, installateurs et outils de Windows ont leur section. Un jeu est reconnu à son dossier (Steam, Epic, Riot, `Jeux`…), et un clic droit corrige. Les désinstalleurs et autres programmes annexes sont dans *Masqués*.
- **En couleurs.** Chaque carte prend la couleur de son icône, et cinq ambiances sont au choix en bas à gauche.
- **Au clavier.** Tapez quelques lettres, puis Entrée. Les flèches changent de programme, Échap efface la recherche, F5 actualise.
- **Clic droit** pour lancer en administrateur, mettre en favori, renommer, ouvrir le dossier ou masquer.

Les applications du Microsoft Store n'ont pas de .exe à ouvrir et n'apparaissent pas.

Lanceur n'envoie rien sur Internet. Ses réglages sont dans `%APPDATA%\Lanceur\lanceur.json`.

## Installer

Il n'y a rien à installer : mettez `lanceur.exe` où vous voulez et ouvrez-le. Il n'est pas signé, donc Windows peut avertir la première fois : *Informations complémentaires*, puis *Exécuter quand même*.

## Développer

Dans ce dossier, avec Rust 1.95 ou plus récent :

| Commande | Effet |
| --- | --- |
| `cargo run` | Ouvre Lanceur, sous Windows |
| `cargo test` | Lance les tests. Ceux de `src/system.rs` demandent Windows |
| `cargo build --release` | Crée `target/release/lanceur.exe` |

Depuis Linux, avec `gcc-mingw-w64-x86-64` : `cargo build --release --target x86_64-pc-windows-gnu`.
