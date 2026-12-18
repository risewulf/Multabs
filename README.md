![Multabs: all your accounts, one window](site/public/banner.jpg)

# Multabs

All your accounts, side by side, in one window.

![Multabs with two Discord accounts open next to each other](docs/multabs.webp)

Two Discord accounts, three GitHub accounts, work and personal Gmail: Multabs keeps them all signed in at once. Each account gets its own isolated session, its own colour and its own tabs.

## Features

- **Any website.** A catalogue of 106 sites, plus any address you type.
- **As many accounts as you like.** Cookies, storage and cache are separate for each one, and survive a restart.
- **Up to four panes.** See several accounts at the same time, with Mac-style tabs you can reorder.
- **Unread counts** on tabs and in the sidebar.
- **Private.** You sign in on the real website. Sessions stay on your computer, and there is no Multabs server.
- **Light and dark**, in English and French.

## Install

Try the interface on the [website](https://risewulf.xyz/multabs/), or download the file for your system from [Releases](https://github.com/risewulf/Multabs/releases).

The app is not signed yet, so your system may warn you the first time:

- **Windows:** choose *More info*, then *Run anyway*.
- **macOS:** open *System Settings*, *Privacy & Security*, then *Open Anyway*.

## Shortcuts

On macOS, use Cmd instead of Ctrl, except to switch tabs with Ctrl+Tab.

| Keys | Action |
| --- | --- |
| Ctrl+T | Add an account |
| Ctrl+W | Close the tab |
| Ctrl+1 to Ctrl+9 | Go to a tab |
| Ctrl+Tab | Next tab |
| Ctrl+Alt+1 to Ctrl+Alt+4 | Number of panes |
| Ctrl+Alt+S | Show or hide names in the sidebar |

## Develop

Needs Node.js 22.18 or later.

```bash
npm install
npm run dev
```

| Command | What it does |
| --- | --- |
| `npm test` | Runs the unit tests |
| `npm run typecheck` | Checks the types |
| `npm run dist` | Builds the installer for your system in `dist/app` |
| `npm run site:dev` | Runs the website locally |
| `npm run catalog` | Rebuilds the site catalogue from `scripts/catalog-source.json` |

`src/main` holds the window and the website views, `src/renderer` the interface, and `src/shared` the logic both use. The website in `site` runs the same interface as a live demo.

### Add a site to the catalogue

Add a line to `scripts/catalog-source.json`, then run `npm run catalog`. To suggest a site for everyone, [open an issue](https://github.com/risewulf/Multabs/issues).

## Licence

[MIT](LICENSE). Site names and logos belong to their owners, who are not affiliated with Multabs.
