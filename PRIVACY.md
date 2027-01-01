# Glint privacy policy

Last updated: 1 January 2027. Applies to Glint for Windows, including Glint Launcher from the Microsoft Store.

**Glint does not send your data to its developer.** It has no account, no ads, no analytics and no telemetry. What it needs to work stays on your PC.

## What Glint uses, and where it stays

| Data | Why | Where it is kept |
|---|---|---|
| Names and locations of files and folders on your drives, and names of installed apps | To find them when you search | An index on your PC. Glint does not index what is inside your files. |
| What you opened from Glint, when, how often, and what you typed to find it | To put your usual choices first | A history file on your PC |
| Results you pinned or hid | To show or hide them | The same history file |
| Titles of open windows | To let you switch to them | Read when you search. Not saved. |
| Your settings | To remember them | A settings file on your PC |
| Error messages and technical details | To help fix problems | A log file on your PC. Glint never sends it. |

Calculations, web searches, window switches, clipboard items and extension results are not added to the history.

## Clipboard history

Clipboard history is off unless you turn it on. When it is on, Glint keeps up to 100 recently copied texts in memory. They are not written to disk, and they are gone when Glint closes. Glint skips text that the copying app marks as private, as many password managers do. Text that is not marked this way is kept like any other, even if it is a password.

## When information leaves your PC

Only when you choose one of these:

- **Web searches and links.** Glint opens the address in your browser. A web search includes the words you typed. The website's own privacy policy then applies.
- **Installing an extension from a Git address.** Glint runs Git, which downloads the extension from the address you entered. That server sees the request, including your IP address.
- **Running an extension.** Extensions are separate programs, usually made by other people. They run with your user rights, so they can read your files and use the network. Glint sends an extension only what you type after its trigger word. Extensions are off until you enable them. Enable only ones you trust.

Glint draws its windows with Microsoft Edge WebView2, which is made by Microsoft. It may send diagnostic data to Microsoft, depending on your Windows settings. See the [Microsoft Privacy Statement](https://privacy.microsoft.com/privacystatement).

If you install Glint from the Microsoft Store, Microsoft handles the download and may give the developer totals, such as install counts and crash reports, under its own privacy policy.

## Security

Glint's files are stored in your Windows user folder and protected by your Windows account. Glint does not encrypt them itself, so other programs running under your account can read them.

## Your choices

In Glint Settings you can:

- clear your usage history, including pinned and hidden results
- turn clipboard history off, or clear it
- choose folders to leave out of the index
- disable extensions

Uninstalling the Microsoft Store version normally removes its data. If you have also used the version from the website, its data can remain in `%APPDATA%\Glint` and `%LOCALAPPDATA%\Glint`. Delete those folders to remove it.

## Changes and contact

Changes to this policy are published on this page with a new date.

Questions? [Open an issue](https://github.com/guizo792/glint/issues/new/choose) or use [Discussions](https://github.com/guizo792/glint/discussions). Both are public, so do not include private information.
