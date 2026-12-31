# Gumdrop

A taskbar, Start menu and Alt+Tab replacement for Windows 11.

**Gumdrop is an unofficial, modified copy of [Smooth by fursonek and contributors](https://github.com/fursonek/smooth).**
It is not made or supported by them, so please don't report its problems there. It is based on their version 0.6.0; their
own description is in [docs/ORIGINAL-README.md](docs/ORIGINAL-README.md).

## Install or update

1. Download [Gumdrop.zip](https://github.com/Wilamaze/smooth-custom/releases/latest/download/Gumdrop.zip).
2. Right-click it and choose **Extract All**.
3. Open the folder and double-click **Install or Update Gumdrop**.
4. Delete the zip and the folder.

Settings are kept, also those from when it was called Smooth. After that, updates are under **Settings → About → Check for updates**.

It needs Windows 11 on a 64-bit Intel or AMD PC. The program is not signed, so Windows may warn you. If your antivirus
blocks it, leave it blocked and open an issue here.

## What is different from the original

**The bar**

- Separate bubbles or one connected bar. Every bubble can go to any side of the screen, and every part into any bubble, by dragging it.
- Folders, the Recycle Bin, dividers, a power button, and more than ten widgets.
- Icons that grow under the pointer, with unread counts and progress if you like.
- Right-click menus with private windows, folders, and recent files, and a menu for the desktop. Files can be dropped on apps and folders.
- Apps in groups like in a dock: pinned, open, and folders with the Recycle Bin at the end.

**Panels**

- Eight styles and any color, including your own themes. Solid, frosted, or liquid glass. A short code shares your appearance with a friend.
- Quick settings with the buttons you choose, including night light, hotspot, airplane mode, and VPN.
- A home panel as a list or in tiles, with music, a timer, to-dos, notifications, and your calendar.
- Start with folders, an alphabetical list of apps, and a search in the middle of the screen.
- A mail panel for Gmail to read, search, answer, star, archive, and delete messages.
- An iPhone panel by way of Phone Link: call and text your contacts by name, answer calls, and see your notifications.
- Pointers in twelve shapes, any size, and your own color, with effects for clicks and trails.
- The weather of the next days under a moving sky, a map with rain, temperature, and wind, and shared calendars such as Apple Calendar.

**Media and calls**

- Everything that is playing in one list. A click opens the app or the exact browser tab.
- The volume of a single app with the mouse wheel.
- Mute, deafen, and leave Discord calls from the bar.
- Download progress on the bar.

**Tools**

- Notes in plain text files, a calculator, spaces that reopen your windows and websites, and window tiling.
- Alt+Tab in five styles, clipboard history, and text recognition in screenshots.
- Notifications on the bar or in the corner, and an option to hide the Windows banners.

Updates are only checked when you click the button. Every version is explained under **Settings → Patch Notes**.

## What it does on your PC

- It watches the keyboard for shortcuts such as the Windows key and Alt+Tab.
- It writes down which apps were open and where, to bring them back when you ask. This stays on the PC and can be
  switched off.
- It shows the picture of your Windows account in Start. That picture stays on the PC.
- It reads notifications to show them. It keeps a clipboard history on the PC, which can be switched off in the settings.
- When you right-click an app it reads the list that the app or Windows keeps for that menu, and which files it opened last. Nothing of
  that is written down.
- For badges, once you switch them on, it looks at what programs tell the taskbar and passes it on to Windows. Apps from the Store keep
  their number in the same list as the notifications.
- To stay quiet while the screen is shared it asks Windows, when something arrives, whether a program takes pictures of the screen.
- The text in a picture is read by Windows itself, on the PC, and only when you ask for it.
- During a call in Discord its buttons press Discord's own Mute and Deafen, the way a screen reader does. It reads whether
  those are on and whether the call goes on, and nothing else there. When it cannot find them it mutes the microphone in
  Windows instead, and undoes that when the call ends. It knows about a call because Windows says which program uses the
  microphone.
- With the sound bars for calls it asks Windows how loud the microphone and Discord are, as the volume mixer does. No sound is
  recorded or read for that.
- The night light has no official switch for other programs. A click on it changes the note in your registry that Windows itself keeps
  about whether it is on, and only when that looks exactly as expected. Otherwise it opens the page in Windows settings.
- To go to the tab in which something plays it looks for the title among the names of the browser's open tabs: when you click
  on it, and when the home panel lists other tabs that were playing. It never looks at the pages.
- It looks in your Downloads folder and at Steam's notes about games for what is being downloaded: names and sizes, never
  the history of a browser. This can be switched off.
- With the Recycle Bin on the bar it asks Windows every few seconds whether there is something in it. Of a folder on the bar it
  reads what is in it when you click it. It copies or deletes files only when you drop them there.
- With a Gmail account, which you add yourself, it keeps an encrypted connection to `imap.gmail.com` and sends your replies through
  `smtp.gmail.com`. The app password is in the Credential Manager of Windows. Messages stay in memory, pictures in them are never loaded,
  and links open in your browser only when you click them.
- With the iPhone switched on, it shows the notifications of Phone Link. When you open the iPhone panel it starts Phone Link in the
  background, if it does not run yet, and keeps its window out of sight. It starts Phone Link by itself only if you switch that on. A reply
  goes to Phone Link the way Windows itself passes it on. For calls, contacts, and messages it reads the window of Phone Link. It types or
  presses something there only when you ask for that: to look for a name, to call, or to send. It sends no key presses, never ends Phone
  Link, and changes nothing in it. People you looked up, recent calls, and the names in your chats are kept in a file that Windows encrypts
  for your account. Messages are not written down.
- While it runs, it turns off the banners and sounds of Phone Link in the notification settings of Windows, and turns them on again when it
  closes. This can be switched off.
- With the menu for the desktop switched on, it notices right-clicks with the mouse. All other clicks are passed on as they are, and
  nothing is written down. It is off during games and can be switched off.
- If you choose one of its pointers, it replaces the pointers of Windows until it closes. If it is closed by force, they are put back too.
- With effects around the pointer switched on, it notices clicks, scrolling, and where the pointer is, everywhere on the screen, and shows the
  effect there. Nothing of that is written down, and it stops during games.
- It goes online for the weather (Open-Meteo) once you search for a town, for calendar links you add, for mail once you add an account,
  and to GitHub when you check for updates. The town you search for and its coordinates go to Open-Meteo, and when
  you open the weather map also those of points on it, wherever you move it.

## How releases are made

Raise the version in `Cargo.toml` and `Cargo.lock`, describe it in `CHANGELOG.md`, sum it up in `crates/shell/src/story/notes.txt`, and
push to `main`. GitHub builds and tests it on
Windows and publishes it. Whether a download was really built here can be checked with
`gh attestation verify smooth.exe -R <owner>/<repo>`.

## License

GPL-3.0, like the original. See [LICENSE](LICENSE).

Weather data by [Open-Meteo](https://open-meteo.com/) (CC BY 4.0). The outlines of the map are made with
[Natural Earth](https://www.naturalearthdata.com/) (public domain). How Windows writes down its night light was learned from the notes of
[win-nightlight-cli](https://github.com/kvnxiao/win-nightlight-cli) (MIT).
