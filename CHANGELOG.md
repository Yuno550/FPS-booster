# Changelog

All notable changes to TweakHawk are listed here, newest first. Versions follow [Semantic Versioning](https://semver.org/).

The app shows this file in **Settings > Updates and what's new**, so each version keeps the same four parts: `### New`, `### Quality of life`, `### Bug fixes` and `### Known limits`, with `####` groups inside them if needed. `app/scripts/changelog.mjs` checks the layout when the app builds.

## [0.1.0-beta.5.2] - 2026-12-15

A small housekeeping patch for beta 5. Updates no longer leave their downloaded installer behind on your PC.

### New

- No new features in this patch; this release focuses on the update clean-up below.

### Quality of life

- **Tidier updates:** when TweakHawk starts, it deletes the installers that earlier in-app updates left in the Windows temp folder (about 4.5 MB each). It only removes TweakHawk's own update installers, and a file still in use is left for the next start.

### Bug fixes

- **Update leftovers:** each in-app update used to leave its downloaded installer in the temp folder, so the space slowly added up over many updates.

### Known limits

- Installers left by updates before this version are removed once you're on this version, on its next start.
- The 20 translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.
- The game strip doesn't show over games in exclusive fullscreen.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.

## [0.1.0-beta.5.1] - 2026-12-15

A small UI polish patch for beta 5. It stops the app window from sliding sideways while scrolling and hides the bright grey Windows scrollbar across the app.

### New

- No new features in this patch; this release focuses on the scroll and scrollbar fixes below.

### Quality of life

- **Hidden scrollbars:** the grey Windows scrollbar is hidden across the sidebar and main area, while mouse wheel, trackpad and keyboard scrolling keep working.

### Bug fixes

- **No sideways drift:** locked horizontal scrolling and sideways overscroll on the page, sidebar and main area so the window no longer slides left or right while scrolling.

### Known limits

- The 20 translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.
- The game strip doesn't show over games in exclusive fullscreen.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.

## [0.1.0-beta.5] - 2026-12-15

The fifth beta. TweakHawk now speaks 21 languages and has a new look: a darker carbon-graphite design with amber accents, a grouped sidebar and a short launch animation. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.

### New

- **21 languages:** pick one in **Settings > General > Language**. Each language shows its name in its own script, from English, Español and Deutsch to العربية, हिन्दी, 日本語 and 中文. Your choice is kept after a restart, and numbers and dates follow it.
- **Right to left:** Arabic and Urdu mirror the whole app. Any line that isn't translated yet shows in English.
- **New look:** a darker carbon-graphite design with Hawk Amber accents, with text contrast that meets WCAG AA.
- **Grouped sidebar:** the 12 tabs are grouped into **Optimize**, **Inspect** and **System**, with the tools you need often kept at the bottom.
- **Launch animation:** a short TweakHawk logo animation with a Welcome line when the app opens. It's shorter and calmer with **Reduce motion** on.
- **Apply plan score:** **Fixes** shows the PC score you'd get after applying your picks, and a note about the backup it makes first.
- **Safety cards:** **Settings > History** shows three cards, **Full rollback**, **System protection** and **Offline failsafe**, that explain how Undo, restore points and the recovery kit keep your PC safe.
- **Game strip corner preview:** **Settings > Display** shows where the game strip will sit as you pick a corner.

### Quality of life

- Home and the status bar now say **Windows Game Mode** for Windows' own setting and **Game mode** for TweakHawk's, so the two aren't mixed up. The Windows fix is called **Turn on Windows Game Mode**.
- Long labels wrap instead of being cut off in narrow windows, and **Undo everything** stays in view in short windows.

### Bug fixes

- **Fixes** no longer promises more points than the room left to 100.

### Known limits

- The 20 new translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.
- The game strip doesn't show over games in exclusive fullscreen.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.

## [0.1.0-beta.4] - 2026-12-13

The fourth beta. It adds read-only explainers for crashes, wake-ups and Storage Sense, a health line for each game profile, and Medal and Xbox Game Bar in the overlay check. None of the new checks change anything on your PC. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.

### New

- **Recent crashes:** **System Status** lists recent app and game crashes from Windows' logs in plain words, and says so when a log couldn't be read. Read only.
- **What woke this PC:** **Settings > This PC** shows what last woke the PC from sleep and which devices are allowed to wake it. Read only.
- **Storage Sense:** **Settings > This PC** shows whether Windows' automatic clean-up is on, how often it runs, and what it does with the Recycle Bin and Downloads, including when a policy manages it. Read only.
- **Game health line:** each saved game in **Game profiles** shows three checks: Windows Game Mode, whether Windows has the running game in Efficiency Mode, and any compatibility flags set for it, for your account or for all users. Read only, with no buttons. A check that Windows won't answer shows **Couldn't verify**.
- **Medal and Xbox Game Bar** are now part of the game overlay check, next to Steam, Discord, NVIDIA, AMD, Overwolf and RTSS. Game Bar counts as on only while Game Bar itself runs. When TweakHawk can't tell, it says **Couldn't verify** instead of guessing.

### Quality of life

- Rescanning after **Apply** or **Undo** keeps the fixes, apps and tasks you ticked. Anything new that the scan finds stays unticked until you look at it.
- **Screen off after 5 minutes on battery** moved to the Moderate group, so it isn't ticked by default.
- Cleaner layout on **This PC**, the crash list, **Look**, the wake card and **Fixes**: section headings show again, long text wraps in a narrow window, and crash times show in your local time.

### Bug fixes

- **Esc** now closes the **Undo everything?** banner and puts the keyboard focus back.
- The restart or sign-out reminder after **Apply** now shows only when a fix really needs it, not after changing the screen-off time.
- The automated play-test in GitHub Actions no longer fails now and then because of animation timing.

### Known limits

- Medal's settings file format isn't documented, so Medal often shows **Couldn't verify**. Medal and Game Bar haven't been checked on a real install yet.
- The game health line hasn't been checked with real games, real anti-cheat or real all-users compatibility flags yet. If one of the two flag lists can't be read but the other has flags, it shows **Flags set** without saying that one list failed.
- The game strip doesn't show over games in exclusive fullscreen.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.

## [0.1.0-beta.3] - 2026-12-13

The third beta. The game strip now gets out of the way by itself while a game with strict anti-cheat runs. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.

### New

- **The game strip hides during anti-cheat games:** while one of these games runs, the strip hides by itself and comes back when the game closes: Valorant, League of Legends, Fortnite, CS2 with FACEIT, Apex Legends, Rust, Dead by Daylight, Elden Ring, PUBG, Rainbow Six Siege, Escape from Tarkov, Destiny 2, DayZ, Arma 3 and Call of Duty. You no longer need to turn it off by hand first.

### Quality of life

- The game strip setting in **Settings** now says that the strip hides itself during anti-cheat games and names a few of them.

### Bug fixes

- The game strip now shows and hides without taking focus away from the game or app you're using.
- If Windows fails to show or hide the game strip, TweakHawk tries again half a second later instead of leaving it in the wrong state.

### Known limits

- The auto-hide has been checked only with test programs that use the anti-cheat names, not with a real anti-cheat game yet.
- Laptops with two batteries and PCs on a UPS haven't been tested with the battery card.
- **Esc** doesn't close the **Undo everything?** banner yet.
- The game strip doesn't show over games in exclusive fullscreen.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.

## [0.1.0-beta.2] - 2026-12-13

The second beta. It adds a game strip, a Look page and a laptop battery card, and polishes the design. Like beta.1, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.

### New

- **Game strip:** a small see-through bar with CPU, GPU and RAM use that sits over games in windowed or borderless fullscreen. Clicks pass through it to the game, and it never touches the game itself: no hooks, no drivers. It's off until you turn it on in **Settings**, where you also pick its corner.
- **Look:** a new page with six Windows appearance switches: dark mode, taskbar on the left, accent colour on the taskbar, hide the search box, hide the Task view button, and show file extensions. Each one changes only your own Windows account (no administrator), is backed up first and read back after, and has its own **Undo**. **Undo everything** covers them too.
- **Battery health** on **This PC**: on a laptop, what the battery holds when full now against when it was new, its health and its charge cycles, plus the screen and sleep times of the power plan in use. Read only. A desktop says there's no battery.
- **Screen off after 5 minutes on battery:** an optional fix on **Fixes**, offered when the screen stays on longer than that on battery (or never turns off). It changes only the on-battery screen time, never sleep and never the plugged-in time, and **Undo** puts the old time back.

### Quality of life

- Better text contrast, so links and notes are easier to read.
- In a narrow window, the pages fold into a **Menu** button. **Esc** closes it, as well as the guide, the welcome screen and the Apply question.
- **See fix** on Home, USB ports and the battery card jumps straight to the right row on **Fixes**.

### Bug fixes

- **Settings > History** and **This PC** no longer show their name twice at the top. Screen readers still hear the section name.

### Known limits

- The game strip doesn't show over games in exclusive fullscreen.
- The Look and battery changes have been tested on sample data and in GitHub Actions, not yet on many real PCs.
- The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.
- Only English for now.

## [0.1.0-beta.1] - 2026-12-13

The first public build of TweakHawk. It's a beta: it passes its tests on Windows in GitHub Actions, but it hasn't been run on many real gaming PCs yet.

### New

#### Check your PC (read only)

- **Check my PC** looks at the power plan, Game Mode, Game Bar capture, startup apps, background apps, temp files, disk space and SSD TRIM, screen refresh rate, GPU driver age, RAM speed and channels, and more, and gives a score out of 100.
- Each setting shows **On**, **Off** or **Couldn't verify**, with a **How we checked** note. A setting Windows didn't report is never guessed as Off, and you can ignore a check you don't care about.
- Hardware checks: whether your screen is plugged into the graphics card, the card's PCIe lanes, Resizable BAR, RAM left at its default speed, your screen's top refresh rate and variable refresh, and Memory Integrity (shown, never changed).
- Knows whether it's on a desktop, a laptop or a gaming laptop, and whether there's a graphics card, and gives advice that fits.
- A background noise list shows what's running besides Windows and what can wake up while you play.
- **USB hub power saving:** the **USB ports** tab shows whether Windows may turn off each USB hub your mouse, keyboard or receiver is on. On a desktop, an optional fix (needs admin) unticks Device Manager's power box on just those hubs, named first, and Undo ticks it again. Laptops only see it, so sleep and battery stay as they are.
- Where it finds OneDrive, a tip says how to unlink and uninstall it yourself in Windows Settings if you don't use it. An **Open Installed Apps** button opens that Settings page, and only that page. TweakHawk never uninstalls it or touches your files.
- **Preinstalled apps:** the background noise list names preinstalled Store apps many people never open, like Phone Link, Clipchamp and Microsoft News, says what each one does and shows the RAM it uses right now. Remove one yourself with **Open Installed Apps**: TweakHawk never removes apps, and Windows Security, the Store, Gaming Services, the Xbox app and graphics driver panels are never listed.
- **Xbox mode:** says whether your Windows version can have Xbox mode, the full screen view for playing with a controller, and where to find it. TweakHawk never turns hidden Windows features on or off.
- **Anti-cheat ready check:** for FACEIT, Riot Vanguard, Battlefield 6 and Call of Duty, a read-only row says whether TPM 2.0, Secure Boot, VBS, Memory Integrity and IOMMU are ready, with where to turn on anything that's off. It costs no points and never tells you to turn a protection off.

#### Fix it, only with your OK

- Every fix is labelled Safe, Optional or Advanced. Advanced fixes are never picked for you.
- **What will this change?** previews every value a fix or preset touches before anything changes.
- Every change saves the old value first, is read back from Windows, and comes back with **Undo all**. **Settings > History** lists each change, with **Put back** for one change at a time.
- Optional Windows restore point before fixes.
- Fixes include the power plan, Game Mode, Game Bar capture, startup apps, Widgets, Windows tips and ads, mouse acceleration, USB selective suspend, Wi-Fi power saving, Fast Startup, hibernation and the Ultimate Performance plan (both desktops only), Accessibility shortcut hotkeys, the older Copilot sidebar, Recall snapshots, and sharing Windows updates with other PCs.
- Three optional RAM fixes: keep noisy preinstalled Store apps from running in the background (Windows 11 Pro and up; apps already on the PC's blocked list stay), stop Edge and Chrome running after you close them, and stop Windows reopening apps after you sign in.
- **Clean up** removes old temp files, crash dumps and game launcher caches. These can't be undone, so they're never picked for you.
- **GPU shader caches aren't junk:** games keep their built shaders there so they don't stutter building them again, so they're not on Clean up. **Reset GPU shader caches** is an Advanced fix that waits for a second box naming the size, for a cache that went bad.
- **Recovery Kit:** export a folder with a copy of your backup and a double-click Undo script.

#### Graphics

- **Graphics mode** presets (Most fps, Balanced, Best looks) for NVIDIA and AMD cards, with their own backup and Undo.
- **Driver panel:** the NVIDIA and AMD driver settings that matter most for games, changed one at a time, each with **Put back**.
- **Game profiles** turn a preset on when a game starts and off when it closes. On laptops with two GPUs, a profile can make Windows run that game on the graphics card.

#### Measure, don't guess

- **fps test** with Intel's free PresentMon: average fps, 1% and 0.1% lows, and stutter spikes.
- **Compare two tests:** says **Keep** only when the gain is beyond run-to-run noise, and otherwise offers **Revert** for just the changes made between the tests.
- **Stutter Autopsy** lists what was going on near each hitch, such as heat, video memory or a busy app.
- **New graphics driver:** a test on a new driver says the first runs rebuild shaders and can hitch, so run it twice and judge the second. When nothing else lined up with its hitches, Stutter Autopsy says they were likely shader compiling.
- **Shader tips:** the scan points NVIDIA users to Shader Cache Size in the driver panel and the NVIDIA App's Auto Shader Compilation, and AMD users to Advanced Shader Delivery in the Xbox app.
- **What held fps back** says whether the graphics card or the CPU was the likely limit.
- **Honest fps:** with frame generation on (DLSS Frame Generation, AMD AFMF or Intel XeFG), much of the fps count is frames the game never made. Where PresentMon marks them, the fps test shows the fps the game made itself next to the fps on screen. Otherwise, frames that alternate the way frame generation does get a "likely on" note.
- **Frame generation tip:** below about 60 real fps (40 for XeFG), the test says frame generation adds input lag you can feel.
- **Input lag and the screen:** the fps test shows the input lag PresentMon measured from your mouse and keys to the screen, NVIDIA Reflex PC latency where the game reports it, and the fps and 1% low that reached the screen. When Windows passed most frames through its slower composed path, it says how to get the faster one.
- **Fair comparisons:** Compare and **Keep** or **Revert** won't score a test with frame generation against one without it, since the made-up frames would look like a gain. With it on in both, they judge the fps the game made itself, and a gain that comes with clearly worse input lag gets **Revert**.
- **Straight to the screen:** each fps test says what share of frames went straight to the screen and not through Windows' compositor, which adds lag, and Compare shows the change between two tests in points.
- **Did a Windows update slow my game?** Each fps test saves the Windows build and the newest update Windows lists. When Windows changed between two tests of a game and nothing TweakHawk sets did, Compare says so, names updates players reported slowdowns with, and points to a newer graphics driver and Microsoft's release health page. TweakHawk never pauses or removes updates.
- **Cool and quiet:** from your own tests, finds the lowest fps cap that kept a game as smooth as uncapped, and how much cooler and less busy the graphics card ran, or suggests a cap to try. You set the cap in the game or the graphics app. TweakHawk sets none.

#### While you play

- **Game mode:** one switch for the fastest power plan, with launchers and cloud sync apps running in Windows' efficiency mode. Everything goes back when you turn it off. If TweakHawk closed during Game mode, it offers to put things back the next time it opens.
- While a game with a profile runs, TweakHawk stops its own readings and animations so it costs next to nothing.
- **My saved good setup** (Drift Guard): tells you when Windows Update or a driver install changes a setting back, and can restore it.
- Optional start with Windows, a tray icon, and shareable game profiles.
- **Background apps tab:** what Chrome, Edge, Discord, Steam, Spotify and Wallpaper Engine cost right now, updated every 2 seconds. Chrome's Memory Saver, Edge's sleeping tabs, and graphics acceleration off for Chrome, Edge or Discord behind a second confirm, each backed up with its own Undo. Steps for what lives inside Discord, Steam and Spotify. It never closes these apps.
- **Stop Wallpaper Engine while you play:** an optional Game mode switch that runs Wallpaper Engine's own stop command when Game mode turns on, freeing its memory and graphics card, and starts it again when Game mode turns off, only if TweakHawk stopped it.
- **System Status tab:** live cards for health, CPU, graphics card, memory, drives and network, with a 60 second line for each, and the top 15 programs by memory, CPU or name, marked Windows, overlay, background or preinstalled. It only reads, and it pauses in Gaming Mode and while the window is hidden.

#### Storage

- **Storage Map tab:** scan a drive and see what fills it as a ranked list and a map of tiles coloured by games, caches, media and Windows. Hover a tile for its size and share, click a folder to go in, and use the trail to go back.
- The scan only reads, can be stopped, and skips links and junctions, so nothing is counted twice. **Look closer** reads a folder the first scan went past. **Open in File Explorer** shows a folder or file; the map never deletes anything.
- **SSD health:** temperature, wear and media errors from Windows' own storage counters, with no driver. A value Windows doesn't give shows as Unknown. Check my PC gets a 0-point row that warns at 70°C or more, 85% wear or more, or any media errors, and the drives show a health badge.
- **Clean up hero:** the Clean up card now opens on how much is ready to review, with a ring, and the full checklist folds out under it.
- **Old installers:** setup files (.exe, .msi, .iso) in the top of your Downloads folder that are older than 14 days. None is ticked to begin with, each has **Open in File Explorer**, and ticked files go to the Recycle Bin after you say yes, so you can put them back.

#### Updates

- **Auto-update:** TweakHawk can check GitHub for a newer version, show what changed, and install it when you press **Update now**. Every download must carry TweakHawk's signature, or it's thrown away. It checks once a day when it starts, and you can turn that off in **Settings > Updates and what's new**.
- **What's new:** the same settings page lists every version's new features, bug fixes and quality of life changes, and TweakHawk points you to it after an update.

#### Safety

- Works offline, with no account, no ads, no telemetry and no kernel drivers. The only time it goes online is the update check, which asks GitHub for the newest version and sends nothing about your PC.
- Never touches Windows Defender or other security features, Windows services, the BIOS, overclocking, or XMP and EXPO, and never turns off Windows Update.
- Never closes your apps and never claims an fps gain it hasn't measured.
- **FACEIT and PawnIO:** when FACEIT and LibreHardwareMonitor or FanControl are both on the PC, a read-only row says FACEIT has blocked the PawnIO driver those apps use. TweakHawk never changes or removes them.
- `fps-booster.ps1`, the PowerShell version, shares the same backup, so either one can undo the other's fixes.
- **Copy my report** makes a bug report with your PC type, parts and check results, without your PC's name.

### Quality of life

- **A new look, midnight and gold:** TweakHawk now wears a deep midnight navy with gold buttons, in place of black and cyan. The PC score on **Home** is drawn as the hawk's amber eye. It blinks every few seconds, and its pupil narrows and opens while a check runs (both hold still with **Reduce motion** on or a game running). Windows High Contrast shows a plain ring. The logo's bolt is gold too.
- **Home** shows the five biggest problems first and folds the rest behind **Show more**, so it stays short.
- **Fixes** has a search box and filters. A picked fix hidden by the search still runs, and Fixes says so.
- Where TweakHawk names OneDrive, it says how to unlink and uninstall it yourself, with a button that opens **Settings > Apps > Installed apps**.
- **Reduce motion** in Settings (or Windows' own animation setting) stops the moving lights.
- **Smoother feel:** screens fade in fast, the lit sidebar tab slides, rows come in one after another after a check, bars and the score ease to new values, and switches, buttons and cards respond with a small spring or lift. It's all short and light on the graphics card, and it stops with **Reduce motion**, Windows' animation setting, or while a game runs.
- After an update, Home offers **See what's new** once.
- **Guide:** a short, step-by-step guide to using TweakHawk, from the welcome screen, the **Guide** button in the sidebar, or **Settings > General**. Its second step sets up a **safety point** (a Windows restore point and the recovery kit) before you change anything.

### Bug fixes

- **Reset GPU shader caches:** TweakHawk itself now checks the size you said yes to and deletes nothing if the caches grew since. The reset also finds the cache newer NVIDIA drivers keep in AppData\LocalLow, and AMD's DxcCache and VkCache, and a yes from an older scan no longer carries over.
- **Background CPU:** Windows Update, Defender and installer parts are no longer named as apps to close, and TweakHawk's own helper programs and its window no longer count as background noise or as Widgets.
- **Power plan:** a fast plan with a non-English name, or one from Process Lasso or your PC maker, no longer reads as slow and no longer gets a fix that switches it down. Laptops and PCs with a battery are never switched to Ultimate Performance.
- **RAM speed:** RAM at its default speed only loses points when TweakHawk can see it's rated faster.
- **Startup apps:** apps whose names only start like a safe one (ZoomIt, Teamspeak, Steam Deck Tools and others) are no longer ticked for you, and more security suites (Trend Micro, F-Secure, G DATA, Emsisoft, Comodo, ZoneAlarm, CrowdStrike, SentinelOne) are never offered.
- **Stutter Autopsy** and **Results** now count stutter the same way.
- **Restore point, powercfg and other Windows tools:** TweakHawk stops waiting if one hangs, instead of staying busy.
- **USB ports** tab refreshes after a fix changes hub power. **Restore setup** shows result chips and the Keep or Undo banner like Apply. Results history counts only fixes, not graphics settings, and its score matches the Home ring.
- The guide window scrolls on short screens, and **Undo** on the banner keeps its notice when something couldn't be put back.
- **Clean up:** temp files, Windows' Temp folder, launcher caches, shader caches and crash dumps no longer say "Deleted 0 files" or show up in History as deleted when nothing was old enough. They now say there was nothing to delete, and if old files were there but all were in use, it's listed as a problem instead of a success.
- **Script:** on PowerShell 7 it now says to use Windows PowerShell instead of a false "app is busy", **-Undo -ScanOnly** is refused instead of running Undo, and Turkish Windows' own scheduled tasks are recognised.
- **Settings tab:** pressing **Settings** after the **History** or **This PC** tab now opens Settings, instead of staying on that tab. Each of those tabs also starts at the top and has its own window title.
- **Undo** on the banner after Apply (and **Revert** after an fps test) now puts back every changed fix, not just the first 20.
- **Settings > History** says "Partly applied, use Undo" when a fix stopped partway, instead of "nothing changed".
- **Recycle Bin:** emptying it now also stops if the bin got smaller since you said yes, since a restored file and a new one could swap places.
- **AMD frame cap:** an older cap left in place no longer counts as your new cap taking effect.
- **USB hub power saving:** if Windows hangs while changing the hubs, TweakHawk stops waiting after a minute instead of staying busy until restart.
- **Script:** the Store background apps fix works again, laptops below their rated RAM speed get a note instead of BIOS steps, PCs that don't list RAM sticks no longer get a single channel warning, and legacy BIOS mode is detected for the Secure Boot row.
- **Recovery Kit:** after **Undo all**, an older kit copy is used up. Its Undo-TweakHawk.cmd now says so and changes nothing, instead of putting old values over settings you changed since.
- **Old FrameForge copy:** opening TweakHawk while an older FrameForge copy is still running now says so and doesn't start a second copy, so the two never change the same settings at once.
- **Backups:** a setting Windows wouldn't let TweakHawk or the script read first is now left alone, instead of being saved as "wasn't there" (which Undo would have deleted). The script also backs up Delivery Optimization's setting correctly now.
- **Delivery Optimization:** TweakHawk now reads and sets the **Allow downloads from other PCs** switch where Windows Settings really keeps it (the Network Service account), not a place Windows never uses. The check needs TweakHawk running as administrator to read it, and says so.
- Undoing from the Recovery Kit no longer writes your PC's name into the kit's backup copy.
- Built-in Intel Arc graphics on laptops is no longer treated as an Arc graphics card, and the newer built-in Arc B370 and B390 are recognised.
- Exporting the Recovery Kit works when OneDrive syncs your Documents folder, and still refuses a folder that a link or junction points somewhere else.
- The Copilot and Recall fixes now say that Undo needs administrator too, and Undo tells you how to finish when it couldn't put them back.
- Clearer wording in **Settings > History**.
- **Background CPU:** a busy Windows part, like Defender or Search, is no longer named as an app to close. It shows as a note to let it finish, and the score doesn't drop for it.
- **USB selective suspend** and **Wi-Fi power saving** now also change the power plan Game mode switches to, so the fix still holds while Game mode is on. Undo puts both plans back.
- **Game overlays:** Steam reads as Off only when every Steam account on the PC has its overlay off. A Steam folder left over from an uninstall no longer counts, and a row the running apps couldn't be read for says so instead of reading as fine.
- **RGB and device apps:** one suite running several programs (like Armoury Crate) now counts once.
- **RAM:** when Windows lists no memory sizes, the row says Couldn't verify instead of showing 0 GB.
- The fps test no longer shows a red PresentMon notice every time the app opens. Only **Check again** says what it found.
- The script now skips fixes that need administrator when it isn't running as one, and says **Nothing changed** when a setting was already right.

### Known limits

- The installer isn't code-signed yet, so Windows SmartScreen warns about it. Check the download against `SHA256SUMS.txt` before running it.
- Auto-update needs a published GitHub release that the app can reach. Until the first one, **Check now** says no update was found.
- Only English for now.
- Some frame generation, like NVIDIA Smooth Motion, may not show in PresentMon at all, so the fps test can't split it out. "Likely on" is a guess from the frame pattern.
- Windows lets only admins read the TPM, so without admin the anti-cheat row says **Couldn't verify** for TPM 2.0.
- The update named on an fps test is the newest one Windows lists, which can be a .NET update and not the one that changed Windows. The Windows build is what Compare goes by.
- Keep or Revert won't judge two tests from different Windows builds, since the update may explain the change.
- Discord's hardware acceleration can only change while Discord is fully closed, because Discord writes its settings file back when it quits. TweakHawk never closes it for you.
- Chrome and Edge say they're managed by your organization while one of their Background apps policies is set. Undo removes it.
