# Smooth, modified

A taskbar, Start menu and Alt+Tab replacement for Windows 11.

**This is an unofficial, modified copy of [Smooth by fursonek and contributors](https://github.com/fursonek/smooth).**
It is not made or supported by them, so please don't report its problems there. It is based on their version 0.6.0; their
own description is in [docs/ORIGINAL-README.md](docs/ORIGINAL-README.md).

## Install or update

1. Download [Smooth.zip](https://github.com/Wilamaze/smooth-custom/releases/latest/download/Smooth.zip).
2. Right-click it and choose **Extract All**.
3. Open the folder and double-click **Install or Update Smooth**.
4. Delete the zip and the folder.

Settings are kept. After that, updates are under **Settings → About → Check for updates**.

It needs Windows 11 on a 64-bit Intel or AMD PC. The program is not signed, so Windows may warn you. If your antivirus
blocks it, leave it blocked and open an issue here.

## What is different from the original

- Eight styles for the shapes of the panels, and any colours with each of them: six themes to begin with, and your own made with a
  colour wheel. For all panels or each its own, see-through as frosted or liquid glass, with outlines or a picture behind them if you like.
- Icons grow a little under the pointer, or a lot, and then they come out of the bar. A dot below an app shows that it is open.
- Everything that plays is in the home panel, one below the other, and a click goes to the app or the very tab of the browser.
- During a call in Discord there are buttons for its Mute and Deafen, and while something downloads there is a ring that shows how far it is.
- Notes in plain text files, a calculator, spaces that open apps in their places and websites with them, and tiling of windows.
- Quick settings with the small buttons you choose, and a player that comes up when you point at the song on the bar.
- Alt+Tab in five styles, and the volume of a single app with the mouse wheel.
- The night light of Windows is switched with one click, and your style and colours can be sent to a friend as a short code.
- Start has folders you can drag into any order, all apps by letter, and a place for hidden apps. It has no pins of its own.
- Patch notes in the settings: every version with what it brought.
- The parts of the bar can stand together, at the sides or anywhere, with folders, the Recycle Bin and dividers next to the apps.
- Files can be dropped on what is on the bar: an app opens them, a folder gets a copy, the Recycle Bin takes them.
- The home panel can be laid out in tiles, notifications can come in at the corner or have a part of the bar, and panels can fill in a wave.
- A right-click on an app shows what it offers: a private window, folders, the files it opened last. The music can have a panel of its own.
- Icons can wear badges and show progress, the banners of Windows can stay away, and the text in a screenshot can be copied.
- The settings have a search, can be moved and resized, and stay open until you close them.
- The lists in the home panel can be minimized.
- The weather has a map of the area with rain, temperature and wind, and units for all of them.
- There is a settings button next to the clock.
- Calendars, such as a shared Apple calendar, show whether they could be read.
- It looks for updates only when you click the button. GitHub activity was taken out.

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
- It goes online for the weather (Open-Meteo) once you search for a town, for calendar links you add, and to GitHub when you
  check for updates. The town you search for and its coordinates go to Open-Meteo, and when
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
