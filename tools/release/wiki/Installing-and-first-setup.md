# Installing and first setup

## What you need

- Windows 10 or 11, 64-bit.
- Visual Pinball X (VPX): your tables play in VPX itself, 10.9 or 10.8.0. If you don't have it, first setup gets VPX 10.9 for you.
- With VPX 10.8.0, the programs it plays with, as you have them now: VPinMAME, B2S Server, PinUP Player, FlexDMD, DOF. VPX 10.9 brings its own add-ons for all of them.
- Your tables (`.vpx` files) and, for tables of real machines, their ROMs.
- For the pictures and videos the app makes of your tables, a graphics card that runs DirectX 12.
- For Future Pinball's tables, if you have some: Future Pinball and BAM, installed by you (see [Future Pinball](Future-Pinball)).
- For VR, if you like: a headset and its VR program on the PC (see [VR](VR)).

## Which build of VPX

The app is made for **VPX 10.9.0 release candidate 4** (build 7482). **Get VPX** downloads it from VPX's releases page on GitHub, and checks it against the checksum GitHub keeps of it before it's kept.

It comes in two builds for Windows, and Get VPX asks which one:

- **Standalone** (the "standard build" on VPX's releases page), which VPX's team recommends: everything VPX needs in one package, with its own VBScript. Play is smoother, and nothing depends on Windows' VBScript, which Microsoft is phasing out. **It plays with VPX's own add-ons only: the classic programs don't run in it** (VPinMAME, B2S Server, PinUP Player, DOF, UltraDMD and FlexDMD). Where you use any of them, Get VPX names them first. With the standalone build, the app switches each to VPX's own add-on, and your ROMs, backglasses and packs stay where they are. Back on the other build, the app sets your classic programs back.
- **With the Windows editor** (the "legacy build" there): VPX as it has been, with Windows' own VBScript and VPX's old Windows editor. The classic programs run in it, besides VPX's own add-ons.

Both keep their settings in the same folder, `%APPDATA%\VPinballX\10.9`, so you can switch between them: once you have one, Settings › Library offers the other.

VPX's earlier builds of its newest code, numbered 10.8.1 and then 10.9, keep working. Where your library's VPX is one of them, Settings › Library says so and offers **Get VPX 10.9.0 release candidate 4 (build 7482)** in its place, keeping each file it replaces so yours can be put back. Moving from an earlier beta, the brightness you set for score displays is made into the new build's scale (it would look far too bright otherwise), and put back with Undo Get VPX. Settings › Library shows the build your tables play in, and whether it's the standalone build. Should VPX's team take that release down, Get VPX brings VPX's newest release of 10.9.0 instead, or else its newest automatic build.

**If you have VPX 10.9.0 beta 1 (build 7267), get the newer build.** VPX's team took beta 1 down for a bug in its editor: saving a table as a folder deletes everything already in the folder you pick. Playing your tables is safe. The app tells you when your VPX is one of the builds with the bug.

**An older processor:** VPX 10.9.0's builds so far, the betas and the release candidates, need a processor with AVX. Intel's older Pentium and Celeron processors, and processors from before 2011, don't have it, and VPX crashes there as a table loads. Get VPX says so on such a PC. VPX's team knows. VPX 10.8.0 plays on it, from its installer on VPX's releases page.

**Color DMDs since beta 2:** VPX plays Serum's `.cROMc` files only. Where a table has just the older `.cRZ`, the app makes the `.cROMc` from it by itself and keeps the `.cRZ`. Colorings in Serum's first format don't play in it any more: Get VPX names the tables that would lose their colors before you choose. See [Score displays](Score-displays#color-dmds).

VPX 10.8.1's builds are the same VPX as 10.9's, numbered before it: they bring VPX's own add-ons too, and a recent one does what this wiki says of VPX 10.9. VPX 10.9 keeps its settings in a folder of its own, `%APPDATA%\VPinballX\10.9`, apart from 10.8.1's `10.8`. The first time, that folder is made from the one before, as VPX's own first start makes it, and the app's settings pages follow whichever VPX plays.

What an older build, such as 5436, doesn't have:

- the app's pause menu (F12 opens VPX's own);
- achievements that count the balls in play or the table's lights (the rest count);
- the score display placed in each backglass file;
- the bass shaker;
- PIN2DMD panels through VPX's own DMDUtil add-on.

## Installing

1. Download the installer from the [Releases page](https://github.com/VPinInfinite/VisualPinballInfinite/releases) on GitHub.
2. Run it. The installer isn't signed yet, so Windows may say it protected your PC: choose **More info**, then **Run anyway**.
3. It installs for your Windows user only, so it doesn't ask for an administrator. The app goes in `%LOCALAPPDATA%\Visual Pinball Infinite`. If your PC lacks Microsoft's WebView2, which draws the app's window, the installer fetches it.

The installer holds the app and the tools it works with: the add-on it puts into VPX for achievements, and its tools for making media and for ROMs and AltSound packs. VPX itself isn't in it: first setup finds yours, or gets VPX 10.9. Nor are Future Pinball and BAM.

## First setup

The first time the app opens, it takes a minute or two to set up.

**Where are your tables?**

- **You already use VPX:** **Use your VPX setup**. The app finds VPX on this PC: its tables folder, VPinMAME's folder with your ROMs, VPX's scripts folder and PinUP's `PUPVideos` folder, and uses them where they are. Nothing is moved or copied, and VPX, PinUP Popper and VPin Studio keep working as before. **Change** beside a folder picks another one. If it found none, **Choose VPX's folder…**: VPX's own folder or your tables' folder, and it finds the rest.
- **You're starting fresh:** **Start a new library** makes the folders (tables, ROMs, scripts, PinUP packs) in a folder you choose, laid out as VPX lays them out, so other programs can use them too. You add tables by dropping their downloads on the app. It asks how the new library keeps each table's files: **Shared folders**, which every VPX reads (recommended), or **A folder for each game**, with its ROM, packs, coloring and music. A folder for each game needs VPX 10.8.1 or newer: VPX 10.8.0, and PinUP Popper starting tables through it, can't start ROM tables kept that way. Settings › Library can move a library of shared folders into a folder for each game later, and put it back.

**VPX.** The app says which VPX it found, and where.

- **VPX 10.9:** it plays your tables. The app starts it when you press PLAY, and comes back when the game ends.
- **VPX 10.8.0 alone:** it plays your tables, and the app offers **Get VPX 10.9.0** to put beside it. VPX 10.8.0 stays, and Settings › Library chooses which one plays. **How they differ** compares them.
- **An older build of VPX 10.8.1 or 10.9:** it plays your tables, and the app offers **Get VPX 10.9.0 release candidate 4 (build 7482)**, the build it's made for, in its place.
- **No VPX, or one older than 10.8.0:** **Get VPX 10.9.0** asks which build you want, standalone or with the Windows editor (see [Which build of VPX](#which-build-of-vpx)). It downloads VPX 10.9.0 release candidate 4, checks it against the checksum GitHub keeps of it, and puts it in VPX's folder, keeping each file it replaces. Where there's no VPX yet, that's the folder your tables folder is in. If VPX is on the PC somewhere the app didn't look, **It's in another folder…** points to it.

The download shows in the bar at the top, and you can carry on meanwhile. **Later** goes on without VPX: Settings › Library › VPX has the same **Get VPX 10.9.0**, and **Undo Get VPX** there takes out what it brought, to the Recycle Bin, and puts back the files it replaced.

**Your screens.** With more than one screen, tick **Open Settings › Screens when setup is done** to place the backglass, score display and topper next. See [Screens](Screens).

**Your controls.** VPX's keys work as they do in VPX, and so do gamepads and cabinet boards, through VPX's own layouts. The step shows the main ones; any action can go on any key or button in Settings › Controls, with a live test of every button, stick and plunger. See [Controls](Controls).

**All set.** Settings › General › **Run it again** runs the setup again at any time, to change a folder too. Settings › Library shows the VPX your tables play in, and where each kind of file lives.

Future Pinball isn't part of first setup: where it's installed, the app finds it by itself, and Settings › Library › Future Pinball shows it (see [Future Pinball](Future-Pinball)).

## If you already play in VPX

- **Your tables play in your own VPX,** with your VPX settings. The app's settings pages change VPX's own settings file, the one VPX's menus change too, so a setting changed in either place is the same setting. VPX 10.8.0 keeps settings of its own, which you change in its own Preferences: the app's pages set VPX 10.9's, and each game in VPX 10.8.0 still gets your controller, sound outputs and volumes, ball trail and supersampling from them.
- **High scores and machines' memory** stay where VPX keeps them, and each table's page shows them.
- **VPX reads what sits beside a table** as it always has: its own settings (`<table>.ini`), a replacement script (`<table>.vbs`), its physics (`<table>.vpp`). The table's page shows each.
- **The programs you play with stay yours.** The first time a table plays in VPX 10.9, each part that has a classic program installed (VPinMAME, B2S Server, PinUP Player, FlexDMD, Windows Media Player, DOF through B2S Server) keeps it, and each part without one gets VPX's own add-on. Machines' ROMs and Backglasses go together, as VPX's own backglass add-on runs a table's machine only with VPX's own PinMAME: VPinMAME and B2S Server are kept where both are installed, else VPX's own two. FlexDMD is kept where it's installed as UltraDMD too, as VPX's own add-on answers both. A classic program that's since been uninstalled is swapped for VPX's own before your next game. Settings › Library › Its add-ons switches them, part by part, those two together.
- **Your ratings come with you,** from PinUP Popper (and VPin Studio, which keeps its ratings there), PinballX and PinballY.

## Updates

The app looks for a new version when it starts, and Settings › General › **Look for a new version** checks at any time. When one is out, it says so, and installs it only when you say, after checking the download was signed with the project's key. Your library and settings stay as they are.

**From an earlier version of the app:** what it kept carries over to VPX. Where there's something to bring, Settings › Library › Your settings › **Bring them to VPX** brings over, once, the screens, sound, controls and picture you set then, keeping VPX's file as it was beside it. Each machine's memory and each table's saved scores go to VPX the first time the table plays, where VPX keeps none of its own.

## Where things are

- **The app:** `%LOCALAPPDATA%\Visual Pinball Infinite`.
- **VPX:** where first setup found it, or where Get VPX put it. Settings › Library shows it.
- **VPX's settings and log:** in VPX's settings folder, `%APPDATA%\VPinballX\10.9\` for VPX 10.9 (`10.8\` for a 10.8.1 build). `VPinballX.ini` holds every VPX setting (the app's settings pages and VPX's menus both change it), and `vpinball.log` is VPX's log. VPX 10.8.0 keeps its own `VPinballX.ini`, in `%APPDATA%\VPinballX` or beside its program.
- **The achievements add-on:** `vpi-achievements`, in the `plugins` folder of VPX's settings folder (or in VPX's own `plugins` folder, for an older build), put there by the app when a table plays.
- **Future Pinball:** where its installer, or yours, put it. Settings › Library › Future Pinball shows it.
- **Your tables and their files:** your own folders, as first setup found or made them. Settings › Library › Folders shows them.
- **The app's own data:** `%APPDATA%\Visual Pinball Infinite`:
  - `Settings.ini`: the app's own settings, your library's folders among them; `Screen presets\` beside it.
  - `Library\`: your favourites, playlists, ratings, plays and choices.
  - `Achievements\`: your achievement packs, and what you've earned.
  - `Physics presets\`: the physics you've kept as presets.
  - `VPS\`: a copy of the Virtual Pinball Spreadsheet's list, and its pictures.
  - `Pictures\` and `Screenshots\`: media the app made, and your screenshots, by table.
  - `Backglasses as they came\`: each backglass file as it was before the app placed the score display in it.
  - `VPX\`: the files Get VPX replaced, kept so they can be put back.
  - `Logs\`: the app's logs, and the problem reports you make.

## Removing it

Uninstall it from Windows' Settings › Apps, like any other program. Your tables, ROMs, VPX and their files live in your own folders, and stay. So does the achievements add-on in VPX's `plugins` folder: delete its `vpi-achievements` folder to take it out too.
