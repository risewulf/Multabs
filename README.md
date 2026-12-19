![Multabs: all your accounts, one window](site/public/banner.jpg)

# Multabs

All your accounts, side by side, in one window.

![Multabs with two Discord accounts open next to each other](docs/multabs.webp)

Two Discord accounts, three GitHub accounts, work and personal Gmail: Multabs keeps them all signed in at once. Each account gets its own isolated session, its own colour and its own tabs.

## Features

- **Any website.** A catalogue of 106 sites, plus any address you type.
- **As many accounts as you like.** Cookies, storage and cache are separate for each one, and survive a restart.
- **Up to four panes.** See several accounts at the same time, with Mac-style tabs you can reorder.
- **Groups.** One click opens several accounts side by side, in the order you chose.
- **A mini window.** Send a video to a small window that stays on top, without stopping it.
- **Fewer ads.** Blocks ads and trackers with EasyList and Liste FR, with a switch for each site. On Windows for now.
- **Updates in one click.** Multabs tells you when there is a new version, installs it and opens again, still signed in. Every update is signed.
- **A backup file** with your accounts, groups, favourites and settings, to find them on another computer. Never your sign-ins.
- **Notifications that say who they are for.** Each one names the account, and a click opens the right tab. Turn them off for one account, or all of them with *Do not disturb*.
- **A browser.** Search, favourites, history and downloads, with the search engine you prefer.
- **An assistant.** Claude, ChatGPT, Gemini or Le Chat in a side panel, signed in with your own account. Or a model running on your computer with Ollama, or your own key.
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
| Ctrl+1 to Ctrl+9 | Go to a tab |
| Ctrl+Tab | Next tab |
| Ctrl+Alt+1 to Ctrl+Alt+4 | Number of panes |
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
| `node tests/blocker.mjs <app>` | Checks that a built app blocks ads, on Windows |
| `node tests/pages.mjs <app>` | Checks that pages stay on screen and come back after a crash, on Windows |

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
