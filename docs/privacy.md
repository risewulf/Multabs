# Privacy policy

Multabs has no server, no account of its own and no statistics. Nobody behind Multabs receives anything about you.

## What stays on your computer

- Your list of accounts, tabs, groups, favourites, history, downloads and settings.
- Your sign-ins. The web engine keeps them in a separate place for each account, and Multabs keeps an encrypted copy of the cookies so that you stay signed in.
- The keys you add for the assistant, in the password store of your system.
- The reasons of the last crashes, in `crashes.txt`.

Removing an account erases its sign-in from your computer. On Windows, the uninstaller can also erase everything Multabs has kept: tick the box when it asks.

## What Multabs asks for by itself

These requests carry nothing about you or your accounts. As with any download, the server sees your IP address.

| What | From | When | To turn it off |
| --- | --- | --- | --- |
| Whether there is a new version | GitHub | A few seconds after Multabs starts, then every 6 hours | Settings, *Look for new versions* |
| The lists of ads and trackers (Windows only) | easylist.to and adblockplus.org | When Multabs starts, if the copy on your computer is over 4 days old | Settings, *Block ads and trackers* (version 0.3.0 still downloads them) |
| The icon of a site that is not in the catalogue | That site | When you open it | |

A new version is only downloaded when you click to install it.

## What is sent because you asked

- **Websites.** A page you open in Multabs talks to its site as it would in a browser, under the privacy policy of that site.
- **Searches.** Words typed in the address bar go to the search engine chosen in the settings.
- **The assistant.** Claude, ChatGPT, Gemini and Le Chat open as websites. With your own key, your questions go to the service you chose (Anthropic, OpenAI or Mistral), with the text of the page only if you ask for it. With Ollama, they go to your own computer.

## The web engine

Multabs shows pages with the engine of your system: WebView2 on Windows, WebKit on macOS and Linux. WebView2 can send diagnostic data to Microsoft, depending on your Windows settings: see the [Microsoft privacy statement](https://privacy.microsoft.com/privacystatement).

## Questions

[Open an issue](https://github.com/risewulf/Multabs/issues). Do not put personal details in it: issues are public.
