![Multabs: all your accounts, one window](site/public/banner.jpg)

# Multabs

All your accounts, side by side, in one window.

![Multabs with two Discord accounts open next to each other](docs/multabs.webp)

Two Discord accounts, three GitHub accounts, work and personal Gmail: Multabs keeps them all signed in at once. Each account gets its own isolated session, its own colour and its own tabs.

## Features

- **Any website.** A catalogue of 106 sites, plus any address you type.
- **As many accounts as you like.** Cookies, storage and cache are separate for each one, and survive a restart.
- **Up to four panes.** See several accounts at the same time, with Mac-style tabs you can reorder.
- **Spaces.** Personal, work, games: each space only shows its own accounts and tabs, and comes back as you left it.
- **Groups.** One click opens several accounts side by side, in the order you chose.
- **A mini window.** Send a video to a small window that stays on top, without stopping it.
- **Fewer ads.** Blocks ads and trackers with EasyList and Liste FR, with a switch for each site.
- **Passwords.** Multabs offers to remember them, apart for each account. On Windows for now.
- **Updates in one click.** Multabs tells you when there is a new version, installs it and opens again, still signed in. Every update is signed.
- **A backup** with your accounts, groups, favourites and settings, in a file or kept up to date in OneDrive, Google Drive, Dropbox or iCloud. A new computer finds it by itself. Never your sign-ins.
- **A quick start.** Tick the sites you use, name your accounts, and bring the bookmarks of your old browser.
- **There in one press.** Choose a few keys, and Multabs shows or hides from any app, or from a game.
- **Notifications that say who they are for.** Each one names the account, and a click opens the right tab. Turn them off for one account, for all of them with *Do not disturb*, or every night with *Quiet hours*. *Reply* opens the conversation in a small window, above what you are doing.
- **A browser.** Suggestions as you type, favourites, history, downloads, pinned tabs, a size for each site, and the search engine you prefer.
- **Extensions.** Add those of the Chrome Web Store. On Windows for now.
- **Translation.** One click translates a page in place with the model of the assistant, or opens it in Google Translate.
- **An assistant.** Claude, ChatGPT, Gemini or Le Chat in a side panel, signed in with your own account. Or a model running on your computer with Ollama, or your own key. It sums up a page, compares the ones on screen and helps you reply.
- **Pictures of a page.** Take one, then copy it, save it or ask the assistant about it.
- **Your colours.** Pick a colour and a background, or use your own picture.
- **A lock.** A code hides everything when Multabs opens, or when you walk away.
- **Go to anything.** Ctrl+K finds an account, a page or a site in a few letters.
- **Private.** You sign in on the real website. Sessions stay on your computer, encrypted, and there is no Multabs server.

## Install

Try the interface on the [website](https://risewulf.xyz/multabs/), or download the file for your system from [Releases](https://github.com/risewulf/Multabs/releases).

The app is not signed yet, so your system may warn you the first time:

- **Windows:** choose *More info*, then *Run anyway*.
- **macOS:** open *System Settings*, *Privacy & Security*, then *Open Anyway*.

What the app sends and to whom is in the [privacy policy](docs/privacy.md).

## Shortcuts

On macOS, use Cmd instead of Ctrl, except to switch tabs with Ctrl+Tab.

| Keys | Action |
| --- | --- |
| Ctrl+K | Go to an account, a page or a site |
| Ctrl+T | New tab |
| Ctrl+W | Close the tab |
| Ctrl+Shift+T | Open the last closed tab again |
| Ctrl+L | Type an address |
| Ctrl+F | Find in the page |
| Ctrl++, Ctrl+-, Ctrl+0 | Larger, smaller, normal size |
| Ctrl+D, Ctrl+H, Ctrl+J | Favourite, history, downloads |
| Ctrl+1 to Ctrl+9 | Go to a tab |
| Ctrl+Tab | Next tab |
| Ctrl+Shift+1 to Ctrl+Shift+9 | All the accounts, then each space |
| Ctrl+Shift+L | Lock |
| Ctrl+Alt+1 to Ctrl+Alt+4 | Number of panes |
| Ctrl+Alt+T | Translate the page |
| Ctrl+Shift+S | Take a picture of the page |
| Ctrl+Alt+S | Show or hide names in the sidebar |
| Ctrl+Alt+A | Open or close the assistant |
| Ctrl+Alt+M | Send the page to the mini window, or bring it back |

## Develop

Multabs is written in Rust with [Tauri](https://tauri.app). It uses the web engine of the system: WebView2 on Windows, WebKit on macOS and Linux. Install Rust 1.95 or later and the [Tauri prerequisites](https://tauri.app/start/prerequisites/), then:

```bash
cargo run
```

| Command | What it does |
| --- | --- |
| `cargo test` | Runs the unit tests |
| `npx @tauri-apps/cli build` | Builds the installer, from `crates/app` |
| `node tests/restart.mjs <app>` | Checks that a built app keeps people signed in |
| `node tests/blocker.mjs <app>` | Checks that a built app blocks ads |
| `node tests/pages.mjs <app>` | Checks that pages stay on screen and come back after a crash, on Windows |
| `node tests/features.mjs <app>` | Checks the lock, spaces, extensions and translation, on Windows |

| Folder | What is in it |
| --- | --- |
| `crates/core` | Accounts, panes, addresses, notifications: everything that needs no window |
| `crates/app` | The window, the websites, the interface (`src/ui`) and the assistant |
| `site` | The website and its live demo, built with `npm run build` |

### Add a site to the catalogue

Add a line to `site/catalog-source.json`, then run `npm run catalog` in `site`. To suggest a site for everyone, [open an issue](https://github.com/risewulf/Multabs/issues).

## Code signing policy

The [code signing policy](docs/code-signing-policy.md) says how the Windows files will be signed, and by whom.

## Licence

[MIT](LICENSE). Site names and logos belong to their owners, who are not affiliated with Multabs.
