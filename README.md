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
- Emoji with a search, kaomoji and GIFs under Win+. in the look of the rest.
- Alt+Tab in five styles, and the volume of a single app with the mouse wheel.
- Start has folders, all apps by letter, and a place for hidden apps. It has no pins of its own.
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
- During a call in Discord its buttons press Discord's own Mute and Deafen, the way a screen reader does. It reads whether
  those are on and whether the call goes on, and nothing else there. When it cannot find them it mutes the microphone in
  Windows instead, and undoes that when the call ends. It knows about a call because Windows says which program uses the
  microphone.
- When you move the time of a song in Apple Music it moves the slider in the window of Apple Music, the way a screen reader does,
  because Apple Music does not let Windows do it. It looks only for that slider.
- To go to the tab in which something plays it looks for the title among the names of the browser's open tabs: when you click
  on it, and when the home panel lists other tabs that were playing. It never looks at the pages.
- It looks in your Downloads folder and at Steam's notes about games for what is being downloaded: names and sizes, never
  the history of a browser. This can be switched off.
- It goes online for the weather (Open-Meteo) once you search for a town, for calendar links you add, and to GitHub when you
  check for updates. The town you search for and its coordinates go to Open-Meteo, and when
  you open the weather map also those of points on it, wherever you move it.
- GIFs come from [KLIPY](https://klipy.com). It is asked only while the page with GIFs is open, and gets the key you have entered and
  the words you search for. A GIF you choose is kept as a file in the temporary folder, the last six of them. Emoji and
  kaomoji are part of the program and need no internet.

## How releases are made

Raise the version in `Cargo.toml` and `Cargo.lock`, describe it in `CHANGELOG.md`, and push to `main`. GitHub builds and tests it on
Windows and publishes it. Whether a download was really built here can be checked with
`gh attestation verify smooth.exe -R <owner>/<repo>`.

## License

GPL-3.0, like the original. See [LICENSE](LICENSE).

Weather data by [Open-Meteo](https://open-meteo.com/) (CC BY 4.0). The outlines of the map are made with
[Natural Earth](https://www.naturalearthdata.com/) (public domain). Names of emoji and words to find them by come from
[unicode-emoji-json](https://github.com/muan/unicode-emoji-json) and [emojilib](https://github.com/muan/emojilib)
([MIT](docs/LICENSE-emoji.txt), Mu-An Chiou). How KLIPY is asked for GIFs was learned from [Solis](https://github.com/canraenn9/solis) (GPL-3.0).
