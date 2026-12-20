# Privacy policy

Multabs has no server, no account of its own and no statistics. Nobody behind Multabs receives anything about you.

## What stays on your computer

- Your list of accounts, tabs, spaces, groups, favourites, history, downloads and settings, and your background picture.
- Your sign-ins. The web engine keeps them in a separate place for each account, and Multabs keeps an encrypted copy of the cookies so that you stay signed in.
- The passwords you chose to save (Windows only). The web engine keeps them, encrypted and apart for each account. Settings, *Browser* erases them all.
- The keys you add for the assistant, in the password store of your system.
- Your conversations with the assistant, encrypted, when it answers from the app itself. Turning off *Remember the pages you open* deletes them.
- The code that locks Multabs, as a fingerprint from which it cannot be read back. The lock hides the window from someone at your computer; it does not encrypt your files.
- The reasons of the last crashes, in `crashes.txt`.

Removing an account erases its sign-in from your computer. On Windows, the uninstaller can also erase everything Multabs has kept: tick the box when it asks.

When Multabs starts for the first time, it looks for other browsers and for a backup in those folders. It reads the bookmarks of a browser only when you click on its name.

## What Multabs asks for by itself

These requests carry nothing about you or your accounts. As with any download, the server sees your IP address.

| What | From | When | To turn it off |
| --- | --- | --- | --- |
| Whether there is a new version | GitHub | A few seconds after Multabs starts, then every 6 hours | Settings, *Look for new versions* |
| The lists of ads and trackers | easylist.to and adblockplus.org | When Multabs starts, if the copy on your computer is over 4 days old | Settings, *Block ads and trackers* (version 0.3.0 still downloads them) |
| The icon of a site that is not in the catalogue, or that you open in the browser | That site | When you open it, then every two weeks | For the browser: Settings, *Remember the pages you open* |
| New versions of the extensions you added (Windows only) | Google, which runs the Chrome Web Store | A few seconds after Multabs starts, then every 6 hours | Settings, *Look for new versions* |

A new version is only downloaded when you click to install it.

## What is sent because you asked

- **Websites.** A page you open in Multabs talks to its site as it would in a browser, under the privacy policy of that site.
- **Searches.** Words typed in the address bar go to the search engine chosen in the settings.
- **The assistant.** Claude, ChatGPT, Gemini and Le Chat open as websites. With your own key, your questions go to the service you chose (Anthropic, OpenAI or Mistral), with the text of the page only if you ask for it. With Ollama, they go to your own computer.
- **Translations.** The button next to the address sends the text of the page to the same service as the assistant, if it answers from the app itself. If not, it opens the page in Google Translate, and Google gets its address.
- **The automatic backup.** If you turn it on, Multabs writes the backup file in the folder you choose. When that folder is the one of OneDrive, Google Drive, Dropbox or iCloud, that service sends the file to its servers. It holds your accounts, groups, spaces, favourites and settings, never your sign-ins or passwords.
- **Pictures of a page.** They stay on your computer until you save, copy or send them. A picture you give to the assistant goes to the same service as your questions.
- **Extensions.** An extension you add comes from the Chrome Web Store. It can read the pages of all your accounts, under the privacy policy of its author.

## The web engine

Multabs shows pages with the engine of your system: WebView2 on Windows, WebKit on macOS and Linux. WebView2 can send diagnostic data to Microsoft, depending on your Windows settings: see the [Microsoft privacy statement](https://privacy.microsoft.com/privacystatement).

## Questions

[Open an issue](https://github.com/risewulf/Multabs/issues). Do not put personal details in it: issues are public.
