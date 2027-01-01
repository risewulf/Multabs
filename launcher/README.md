# Lanceur

Tous les jeux et les programmes de l'ordinateur sur un seul écran, comme sur une console. Pour Windows 10 et 11. C'est une petite application à part, qui n'a pas besoin de Multabs.

- **Vos jeux arrivent seuls.** Ceux de Steam et d'Epic Games sont trouvés sans rien faire, avec les affiches, les images et le temps de jeu que Steam garde sur l'ordinateur. Lanceur ajoute le menu Démarrer, le Bureau, les Téléchargements et les dossiers de votre choix.
- **À la manette.** Xbox ou PlayStation : la croix ou le stick pour se déplacer, A pour jouer, X pour les options, Y pour chercher, LB et RB pour changer de page, Start pour le menu. Un clavier à l'écran sert à écrire.
- **Ou au clavier et à la souris.** Les flèches et Entrée, ou tapez directement le nom d'un jeu. Tab ouvre les options, F10 le menu, F11 passe du plein écran à une fenêtre. À la souris, un clic choisit et un second lance.
- **Reprendre.** Les derniers jeux sont en premier, avec le temps passé dessus. Pour un jeu sans Steam, Lanceur compte le temps s'il l'a lancé lui-même et reste ouvert.
- **Une affiche pour chaque jeu.** Sans affiche, Lanceur en fait une aux couleurs de l'icône. Options, puis *Choisir une affiche*, pour mettre la vôtre.
- **Rien n'est déplacé ni supprimé.** Lanceur retient seulement où sont les fichiers.
- **Rangé.** Les installateurs, les outils de Windows et les programmes masqués sont dans le menu, à part.

Les applications du Microsoft Store et du Xbox Game Pass n'apparaissent pas.

Lanceur n'envoie rien sur Internet. Ses réglages sont dans `%APPDATA%\Lanceur\lanceur.json`.

## Installer

Il n'y a rien à installer : mettez `lanceur.exe` où vous voulez et ouvrez-le. Il n'est pas signé, donc Windows peut avertir la première fois : *Informations complémentaires*, puis *Exécuter quand même*.

## Développer

Dans ce dossier, avec Rust 1.95 ou plus récent :

| Commande | Effet |
| --- | --- |
| `cargo run` | Ouvre Lanceur, sous Windows |
| `cargo test` | Lance les tests. Ceux de `src/system.rs` et `src/pad.rs` demandent Windows |
| `cargo build --release` | Crée `target/release/lanceur.exe` |

Depuis Linux, avec `gcc-mingw-w64-x86-64` : `cargo build --release --target x86_64-pc-windows-gnu`.
