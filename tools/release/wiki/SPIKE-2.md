# SPIKE 2

Stern's SPIKE 2 games run Stern's own program for the machine. [SPIKE 2 VPX](https://github.com/ajbergh/spike2-vpx), Adam Bergh's open-source program, runs that program beside VPX, from your own copy of the game's card, for the VPX tables it supports, and the app is its front end: it finds it, prepares tables with your card through it, and plays them from your library with the pause menu. SPIKE 2 VPX isn't part of the app: it's its maker's own, free, and installed by you. The app's support for it is basic, a first step.

## Getting SPIKE 2 VPX

Settings › Library › **SPIKE 2 VPX** says where it is, its version, and how many of your tables it has prepared. Where it isn't found, **Its download page** opens its releases' page. Its installer asks for administrator rights and sets up WSL 2, Windows' own Linux, which may want a restart. **Look again** looks for it once it's installed.

**Open SPIKE 2 VPX** opens its own window, where its own settings are: its sound, VR and its cabinet setup.

- **The VPX it starts:** SPIKE 2 VPX starts the VPX its own settings choose. Where that isn't the VPX the app plays your tables with, the part says so: choose it in SPIKE 2 VPX's own window.
- **Stern's screen:** a SPIKE 2 game shows Stern's own screen beside VPX. With **Where the score display shows**, before each game the app sets it in SPIKE 2 VPX where Settings › Screens puts the score display in a window of its own. With the score display inside the table's window, or off, and with **As SPIKE 2 VPX places it**, SPIKE 2 VPX places it, as its own Cabinet Setup says.

## Your card

SPIKE 2 VPX needs the game's own program: Stern's SD card image for the machine, as Stern names its downloads (`<game>-<version>.Release.<size>.sdcard.raw.zip`, or the image inside it). The app never opens the card: SPIKE 2 VPX's own code reads it. A card for one of Stern's SPIKE 3 games (`….sdcard-secure.raw.zip`, Stern's newest board) isn't for SPIKE 2 VPX, and the app says so.

## Preparing a table

SPIKE 2 VPX supports particular VPX tables of each game, particular releases of them, and lists them itself. The app offers it only for those. On such a table's page, **Play this table with**, at the top of **What it holds**, has **SPIKE 2 VPX, with your Stern card…**: choose it, then your card in Windows' file picker. SPIKE 2 VPX prepares a copy of the table for it, the tasks list showing how it goes, and the copy becomes a build of its own: its tab plays it with the card, and the table you had stays as it was.

Or drop the card on the app:

- on the page of a table SPIKE 2 VPX supports, it prepares that table with it;
- on a build SPIKE 2 VPX made, the build gets that card in place of its own;
- anywhere else, the app lists the builds of your tables SPIKE 2 VPX supports for that game, the one it made with that game's card first, and asks which to prepare. Where none of yours is one it supports, the app names the ones it does.

A build SPIKE 2 VPX made says **With your Stern card, …** under **Play this table with**, and **Change its card…** gives it another.

## Playing

**PLAY** on a SPIKE 2 build starts it through SPIKE 2 VPX's own launcher, with its card. The tasks list shows its start, and the app steps aside once VPX opens, coming back when the game ends; the game counts as a play. While it plays, **F12** or a controller's menu button opens the app's pause menu (see [Playing](Playing#the-pause-menu)). Where it doesn't start, the app says what SPIKE 2 VPX said, and everything it printed is in the app's `Logs\spike2.log`.

- **VR:** SPIKE 2 VPX plays its games in VR itself: tick **Enable VR** beside **Play** in its own window's **Games**, then play it from the app. **Play it in VR** isn't for SPIKE 2 builds.
- **Test it** isn't either: it runs VPX by itself.

## In your library

A table SPIKE 2 VPX has prepared has a **SPIKE 2** tag, as Future Pinball's have **FP** and VPX's **VPX**. Its page says what plays it, and says so where SPIKE 2 VPX isn't on the PC any more, or where its card isn't there now (**Change its card…**).
