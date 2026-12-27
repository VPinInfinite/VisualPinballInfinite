# SPIKE 2 and VPMU

Stern's SPIKE 2 games, and other machines PinMAME doesn't run — Chicago Gaming's remakes and newer games from Spooky Pinball, American Pinball and others — play in VPX through [VPMU](https://github.com/VPMUnleashed/vpmu), an add-on for VPX 10.9 and newer by its own makers. A table made for VPMU plays in VPX like any other table; its machine runs from a set VPMU makes from your own copy of the game's software (for a SPIKE 2 game, Stern's SD card image). The app gets VPMU for you, makes the sets through it and plays the tables. VPMU isn't part of the app: it's its makers' own, free.

[SPIKE 2 VPX](https://github.com/ajbergh/spike2-vpx), Adam Bergh's open-source program, plays these tables through VPMU too, with extras of its own, and you can play a table through it instead (see [Through SPIKE 2 VPX](#through-spike-2-vpx)).

## Getting VPMU

Settings › Library › **VPMU** says whether it's in VPX, its version, how many of the sets it runs are made, and how many of your tables are made for it. Where it isn't there, **Get VPMU** fetches its newest release from its makers' GitHub page, checks the download against the checksum GitHub keeps of it, puts it in VPX and turns it on. Where a newer release is out, **Update to …** puts that one in. VPMU runs in VPX 10.8.1 and newer. Quit VPX first: it writes its settings back as it quits.

## Tables made for VPMU

VPS lists the tables made for VPMU among a game's **Table files**. In your library they have a **VPMU** tag. A table's page has a line saying what runs its machine, and a **VPMU set** row under **What it holds**: **Made**, **Not made** or **Not right**. A VPMU set isn't a ROM PinMAME knows: the app doesn't check it as one, the ROMs page marks it as VPMU's, and Tools › AltSound and Tools › Color DMD leave these tables out.

## Making a set

VPMU makes a set from your own game software: for a SPIKE 2 game, Stern's SD card image for the machine, as Stern names its downloads (`<game>-<version>.Release.<size>.sdcard.raw.zip`, or the image inside it). The app never opens it: VPMU's own code reads it.

- On a table's page: **Make it…** on its **VPMU set** row, then the file in Windows' file picker.
- On Settings › Library › **VPMU**: **Make sets from a folder…** makes one from each file in a folder, **From one file…** from one.
- Or drop the card on the app.

Each takes a minute or so, the tasks list showing how it goes, and some sets are several GB. A card for one of Stern's SPIKE 3 games (`….sdcard-secure.raw.zip`, Stern's newest board) isn't one VPMU runs, and the app says so. **Open VPMU** opens VPMU's own window: its games and their sets, and its checks.

## Playing

**PLAY** plays a table made for VPMU in VPX, as any table, with the pause menu (see [Playing](Playing#the-pause-menu)). Where VPMU isn't in VPX, or the table's set isn't made, the app says so before VPX starts.

## Through SPIKE 2 VPX

SPIKE 2 VPX 1.0 and newer play tables made for VPMU in VPX through VPMU, with their own settings: they make the set from your card where it isn't made, place Stern's LCD on your screens, and light a cabinet's toys from the game. To play a table through it, choose **SPIKE 2 VPX** in **Play this table with**, at the top of **What it holds**. It pairs the table with its game in its own library — with the table's set where that's made, else with your card, chosen in Windows' file picker — the tasks list showing how it goes, and the table plays through it from then on, with a **SPIKE 2** tag. **Change its card…** gives it another card; choosing VPX in **Play this table with** plays it in VPX again. SPIKE 2 VPX keeps one table for a game and card: pairing another table of the same game plays the first one in VPX directly again, and the app says so.

Settings › Library › **SPIKE 2 VPX** says where it is, its version, and how many of your tables made for VPMU it has paired. Where it isn't found, **Its download page** opens its releases' page, and **Look again** looks for it once it's installed. Its installer needs no administrator rights; it isn't signed, so check its checksum, on its release page, before you run it. **Open SPIKE 2 VPX** opens its own window, where its own settings are.

- **The VPX it starts:** SPIKE 2 VPX starts the VPX its own settings choose. Where that isn't the VPX the app plays your tables with, the part says so: choose it in SPIKE 2 VPX's own window.
- **Stern's screen:** with **Where the score display shows**, before each game the app sets Stern's screen in SPIKE 2 VPX where Settings › Screens puts the score display in a window of its own. With the score display inside the table's window, or off, and with **As SPIKE 2 VPX places it**, SPIKE 2 VPX places it, as its own Cabinet setup says.

**PLAY** starts the table through SPIKE 2 VPX's own launcher, **Play it in VR** in VR. The tasks list shows its start, and the app steps aside once VPX opens, coming back when the game ends; the game counts as a play, and **F12** or a controller's menu button opens the app's pause menu. Where it doesn't start, the app says what SPIKE 2 VPX said, and everything it printed is in the app's `Logs\spike2.log`.

Tables SPIKE 2 VPX prepared before its 1.0, when it ran Stern's program on its own engine, don't play in its 1.0 and newer: their pages say so. The game's table made for VPMU does.
