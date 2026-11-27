# FrameForge research backlog: what moves fps, lows, lag and ping

Written Nov 27, 2026. This is research only: no app code changes came with it. Nothing here is built.

## How to read this

- **Evidence labels:**
  - **Measured** means someone ran a test with frame-time or latency numbers, and the source is linked.
  - **Documented** means Microsoft, Intel or the vendor says it, with no numbers.
  - **Reasoned** means it follows from how Windows works, but nobody has published numbers on it. Treat Reasoned items as a "test it with Compare two tests" idea, not a promise.
- **Impact:**
  - **High** means it helps most PCs that have the problem.
  - **Medium** means it helps a fair share of them.
  - **Situational** means it only helps some setups.
- **The rules:** every proposal below keeps the house rules.
  - Scans are read-only.
  - Changes need the user's OK, a backup first, a read-back and a clean Undo.
  - No services, Defender, Windows Update, BIOS, overclocking, kernel drivers, internet calls or downloads.
  - Never close the user's apps, and never claim an fps gain nobody measured.
- **On/Off/Unknown:** every check must report Unknown, not Off, when the read fails. That's how Phase A's tri-state works today.

## What FrameForge already has (so nothing below repeats it)

From `rules.rs`, `noise.rs`, `preview.rs`, `autopsy.rs`, `usb.rs`, `calm.rs` and `platform/windows/`:

- **Power and Windows settings:**
  - Power plan (with X3D rules), battery saver, charger plugged in or not, PC type.
  - Game Mode, Game Bar capture and Game DVR, GPU scheduling (opt-in trial), optimizations for windowed games.
  - Visual effects, transparency, background apps, Widgets and web search, tips and ads, Memory Integrity (note only).
- **Graphics, screen and RAM:**
  - GPU driver age, refresh rate (with a fix), the screen's own top rate from EDID, variable refresh.
  - Which GPU each screen is wired to, other GPU, PCIe lanes, Resizable BAR (Arc-aware).
  - RAM size, speed (XMP/EXPO hint) and channels.
- **Storage and clean-up:**
  - Disk space, drive type and TRIM, all for the Windows drive only.
  - Temp files, GPU shader caches.
- **Background programs:**
  - Startup apps with a "runs in the background" tag, top RAM users.
  - The Background noise card (overlays, RGB suites, cloud sync, widgets).
- **Input and USB:**
  - Mouse acceleration, USB selective suspend.
  - USB port finder with a fast-polling CPU note.
- **Network:** Wi-Fi vs cable, as an Info row only.
- **GPU presets and driver panel:** NVIDIA and AMD, including low latency settings.
- **Game mode and Calm Windows:** fastest plan, efficiency mode for launchers and sync apps, one RAM trim only when RAM is tight, and a crash-safe put-back. Gaming Mode has zero overhead.
- **fps tests:**
  - Average fps, 1% and 0.1% lows and spikes, through PresentMon.
  - What held fps back, NVIDIA slowdown reasons and AMD hotspot.
  - Stutter Autopsy, which records VRAM, the top other CPU user and the top other disk user around each hitch.
  - Keep or Revert and Drift Guard.

## Candidate features

### 1. Background bloat and wake-ups

#### 1.1 Third-party scheduled tasks audit
- **Category:** Read-only check, with an optional Reversible fix later.
- **What it fixes:** 1% lows and stutter, when an updater or OEM tool wakes up mid-game.
- **Impact:** Situational. It's Medium on OEM laptops, which ship many vendor tasks. The evidence is Reasoned: no published frame-time test exists for scheduled tasks specifically.
- **Detection:**
  - Use the Task Scheduler COM API (`ITaskService::Connect`, then walk `ITaskFolder::GetTasks` with `TASK_ENUM_HIDDEN`).
  - Skip everything under `\Microsoft\`. That covers Windows Update, Defender and maintenance, and FrameForge never touches them.
  - For each remaining task, read its author, whether it's enabled, its triggers, and its action's exe.
  - Flag a task only when both of these are true:
    - Its trigger fires on logon, on idle, on a timer every 4 hours or less, or on an event.
    - Its exe matches a list of known updaters and OEM tools (Adobe, Google, Edge Update, the ASUS, MSI, Lenovo, HP and Dell utilities, Razer, Logitech).
  - Unknown when the COM call fails. It must never guess from the name alone.
- **Undo (if a fix is added):**
  - `IRegisteredTask::put_Enabled(VARIANT_FALSE)`, documented at learn.microsoft.com, `nf-taskschd-iregisteredtask-put_enabled`.
  - Backup: the task path and its old Enabled value, in the shared backup.json, under the same lock as today.
  - Read-back: `get_Enabled`.
  - Undo calls `put_Enabled(VARIANT_TRUE)` and nothing else.
  - The Undo allowlist must follow the same "only back on" rule as the StartupApproved fix from hunt 3: a tampered backup can only re-enable a task. It can never disable, delete or create one.
- **Safety:**
  - Not a service.
  - It must exclude every security product's tasks (Norton, McAfee, Bitdefender, Kaspersky, ESET and others), because they count as security under the rules.
  - It must exclude anything under `\Microsoft\`.
  - Some tasks need admin to change, so the fix shows them but can't apply them without admin. It never elevates silently.
- **Effort:** Medium. The COM work is in the Windows layer, and the matching rules are in `core`.

#### 1.2 "Started during your test" in Stutter Autopsy
- **Category:** Results insight.
- **What it fixes:** stutter. It answers "what woke up right when my game hitched?".
- **Impact:** Medium. The evidence is Reasoned. It uses the same correlation idea Autopsy already uses for CPU and disk.
- **Detection:**
  - Autopsy snapshots already list processes. Add the process start time (`GetProcessTimes` creation time).
  - Any non-game process created after the test began and within 1.5 s (`WINDOW_SECS`) of a hitch gets named. Example: "GoogleUpdate.exe started 0.4 s before this hitch".
  - Unknown when the start time can't be read.
- **Undo:** none. It's read-only.
- **Safety:** read-only, no closing of apps. The advice points to item 1.1 or to the app's own settings.
- **Effort:** Small. It extends `autopsy.rs` and the snapshot reader.

#### 1.3 RGB and OEM suite list, plus a guided A/B
- **Category:** Results insight, plus a list update.
- **What it fixes:** 1% and 0.1% lows.
- **Impact:** Situational.
- **Evidence:** Measured, but by one author.
  - How-To Geek (syndicated on Yahoo Tech, Nov 2025) used CapFrameX with SignalRGB running.
  - Marvel Rivals and Starfield showed worse 1% and 0.2% lows. RDR2 was within the margin of error.
  - Average fps barely moved.
  - Armoury Crate and iCUE were named as similar, but weren't tested.
- **Detection:**
  - Add the missing names to `noise::RGB` and `CALM_APPS`: MSI Center, Dragon Center, Alienware Command Center, OMEN Gaming Hub, Lenovo Vantage and Legion Toolkit (show only), Gigabyte Control Center, Aura Sync, Corsair's `iCUEDevicePluginHost`, and the Razer Synapse 4 process names.
  - When one is running during a test, Results offers: "Quit <app> yourself from its tray icon, run the same test again, then Compare".
  - FrameForge never closes it.
- **Undo:** none.
- **Safety:** read-only. Closing the app is left to the user.
- **Effort:** Small.

#### 1.4 Other GPU users during a test
- **Category:** Results insight.
- **What it fixes:** average fps and 1% lows. Examples are a browser video or a Discord stream on a second screen, OBS, or Wallpaper Engine.
- **Impact:** Situational. The evidence is Reasoned: there are many user reports, but no controlled test was found.
- **Detection:**
  - `live.rs` already reads `\GPU Engine(*)\Utilization Percentage` through PDH. The instance names carry `pid_NNNN_..._engtype_3D` (and Copy and VideoDecode).
  - Sum the 3D and VideoDecode engines per pid, leaving the game's own pid out. Add the top other GPU user to each Autopsy snapshot.
  - Flag it when that user averages 5% or more of the GPU over the test.
  - Unknown when PDH fails.
- **Undo:** none.
- **Safety:** read-only. The advice is "turn off hardware acceleration in <app>'s own settings, or pause the video, then Compare".
- **Effort:** Small to Medium.

#### 1.5 More than one overlay hooked into the game
- **Category:** Read-only check, shown in Results.
- **What it fixes:** stutter, and crashes from overlays fighting.
- **Impact:** Situational. The evidence is Reasoned.
- **Detection:**
  - Today the noise card counts running overlay apps.
  - The stronger signal is which overlay DLLs sit inside the game process:
    - `EnumProcessModulesEx` on the game pid, which needs only `PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ`.
    - Match against `GameOverlayRenderer64.dll` (Steam), `DiscordHook64.dll`, `RTSSHooks64.dll`, `owclient.dll` (Overwolf), `nvspcap64.dll` (NVIDIA overlay), the Medal hook and the Game Bar presence.
  - Two or more is a Warn.
  - Unknown when the game blocks the read. Anti-cheat often does, so it must never say "none".
- **Undo:** none.
- **Safety:** read-only and never injects.
  - Some anti-cheats dislike handles to the game, so read once, right after the test, and only with `PROCESS_QUERY_LIMITED_INFORMATION`.
  - If that's not enough, use the process list alone.
- **Effort:** Medium. The anti-cheat care needs testing on real games.

### 2. Storage, memory and asset streaming

#### 2.1 Game library drives
- **Category:** Read-only check.
- **What it fixes:** load times, and streaming stutter in open-world games.
- **Impact:** High when a game sits on a hard drive.
- **Evidence:** Measured.
  - PCWorld, Feb 2025: Marvel Rivals loaded in 8 s on an SSD and 67 s on an HDD. Cyberpunk 2077 loaded in 6 s and 63 s.
  - PC Gamer's Forspoken test, Jan 2023: about 1 to 2 s per scene on a PCIe 4.0 SSD and about a minute on a 7,200 RPM HDD.
- **Detection:**
  - Today FrameForge only checks the Windows drive. Find game folders from local files, with no internet:
    - Steam: `HKCU\Software\Valve\Steam\SteamPath`, then `steamapps\libraryfolders.vdf`.
    - Epic: `C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item` (`InstallLocation`).
    - Xbox app: `.GamingRoot` at drive roots.
  - Map each folder to its volume and physical disk.
  - Read the media type the same way the scan does now, through `IOCTL_STORAGE_QUERY_PROPERTY` (`StorageDeviceSeekPenaltyProperty`), and the bus type (`StorageAdapterProperty`, to tell NVMe from SATA).
  - Report free space per library drive.
  - Unknown for any drive that can't be read.
  - Parse the VDF and JSON in `core` with strict limits on size, path and number of entries, because these files are user-writable.
- **Undo:** none. The advice is to move the game with the launcher's own "Move install folder".
- **Safety:** read-only, local files only.
- **Effort:** Medium.

#### 2.2 Page file turned off or too small
- **Category:** Read-only check.
- **What it fixes:** crashes and freezes in big games, not fps.
- **Impact:** Medium, for people who followed "turn off the page file" advice.
- **Evidence:** Documented. Microsoft's "Introduction to the page file":
  - The commit limit is RAM plus all page files.
  - When commit reaches the limit, processes may not get memory, which "can cause freezing, crashing, and other malfunctions".
  - A page file can be needed for crash dumps.
- **Detection:**
  - Read `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PagingFiles` (REG_MULTI_SZ). An empty value means no page file. `?:\pagefile.sys` means system-managed.
  - Also read `GlobalMemoryStatusEx` (`ullTotalPageFile` is the commit limit).
  - Bad when there's no page file. Warn when it's a fixed size and the commit limit is under 1.5 times RAM.
  - Unknown when the registry read fails.
- **Undo:** no fix. It's an HKLM write, outside Undo's allowlist on purpose. Give the steps: System > About > Advanced system settings > Performance > Advanced > Virtual memory > System managed size.
- **Safety:** read-only.
- **Effort:** Small.

#### 2.3 Stutter after a driver update
- **Category:** Results insight.
- **What it fixes:** stutter, while shaders rebuild.
- **Impact:** Situational. The evidence is Reasoned: drivers drop their shader caches when the version changes, so the first runs compile again.
- **Detection:**
  - Each saved test already stores the driver version.
  - When Compare shows more spikes and the driver changed between the two tests, say so: "Your driver changed between these tests. Games rebuild shaders after an update, so play a few minutes, then test again before you judge."
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small. It goes in `runs.rs` and the compare view.

#### 2.4 SSD nearly full, on game drives
- **Category:** Read-only check. It extends Disk space to the library drives from item 2.1.
- **What it fixes:** writes during updates and shader caching. Game reads mostly don't care.
- **Impact:** Situational.
- **Evidence:** mixed, so the check must not overclaim.
  - TechPowerUp measured that once the SLC cache is used up, writes drop. The Samsung 980 Pro fell from 4 GB/s to 1.5 GB/s, and the ADATA SX8200 Pro fell from 2.7 GB/s to 1 GB/s.
  - The same 980 Pro review says the cache didn't shrink as the drive filled. On many QLC drives the cache does shrink.
  - So FrameForge should say "keep 15 to 20% free for updates and shader caches", which is today's wording. It should not claim "stutter".
- **Detection:** the same free-space rule as the Windows drive, per library drive.
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small, once item 2.1 exists.

#### 2.5 DirectStorage readiness
- **Category:** Info only.
- **What it fixes:** load times in the few games that use it.
- **Impact:** Situational.
- **Evidence:** Documented. Microsoft's DirectStorage post says games must build it in, the full storage-stack gains are on Windows 11, and games still run on older drives. Measured in Forspoken (PC Gamer): no meaningful fps difference between SSD types.
- **Detection:** NVMe bus type from item 2.1, plus Windows 11. Show it as one line of the library-drive row, never as a score penalty.
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small.

### 3. Display, DWM and input

#### 3.1 Mixed refresh rate screens
- **Category:** Read-only check.
- **What it fixes:** stutter on the fast screen while a 60 Hz screen shows video.
- **Impact:** Situational on current Windows. It's High on Windows 10 before version 2004.
- **Evidence:** Documented and Reasoned.
  - Blur Busters reports that Windows 10 2004 made the compositor run at the fastest screen's rate.
  - A residual effect remains with one compositor thread.
  - Windows 11 Insider builds added per-screen dynamic rates (Tom's Hardware, Jul 2023).
- **Detection:**
  - Use `QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS)`. Each path's `targetInfo.refreshRate` is already read for the main screen.
  - Bad on builds below 19041 when the rates differ. Info on newer builds when a second screen runs at a different rate, with one line: "if you see stutter while a video plays on the other screen, pause it or test with it off".
  - Unknown when the call fails.
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small.

#### 3.2 Do Not Disturb while gaming (Windows 11)
- **Category:** Read-only check, possibly a Reversible fix later.
- **What it fixes:** pop-ups that pull a game out of fullscreen, and distraction.
- **Impact:** Situational. The evidence is Documented: Microsoft's Settings page has "Turn on do not disturb automatically", with "When playing a game" and "When using an app in full-screen mode".
- **Detection:** the stored value isn't documented by Microsoft.
  - Before building, find it on a real PC with Process Monitor, then check it holds across two Windows builds.
  - Until then, the row is Unknown with steps, never a guess.
- **Undo:** only once the value is confirmed and it is the user's own HKCU switch. Use the usual backup, read-back and Undo, through the same `preview.rs` target list.
- **Safety:** HKCU only. It's not under Policies, so it stays inside the hunt-3 Undo allowlist.
- **Effort:** Small, once the value is known.

#### 3.3 HDR and Auto HDR: no check proposed
- Microsoft's Auto HDR page mentions no performance cost.
- Turning Auto HDR on also turns on Optimizations for windowed games, which moves DX10 and DX11 games to flip model and lowers frame latency (Microsoft).
- Flagging Auto HDR as a cost would be a claim nobody measured. Leave it out.

#### 3.4 Audio: no check proposed
- Sample-rate mismatch and exclusive mode change the sound's own delay, not the game's frame times.
- There's no source showing an fps or input-lag effect. Leave it out, so the scan stays credible.

### 4. Online games: network and jitter

#### 4.1 Ethernet link speed and duplex
- **Category:** Read-only check.
- **What it fixes:** packet loss from a bad cable or a duplex mismatch, and slow downloads.
- **Impact:** Medium. Note that 100 Mbps by itself doesn't add ping; a half-duplex link drops packets.
- **Evidence:** Documented. Intel's "Ethernet Link Speed Capped at 100 Mbps": "almost always an issue with an Ethernet cable", and check that Speed & Duplex is on Auto Negotiation.
- **Detection:**
  - `GetIfTable2`, using `MIB_IF_ROW2` with `InterfaceAndOperStatusFlags.HardwareInterface`, `PhysicalMediumType == NdisPhysicalMedium802_3` and `MediaConnectState == Connected`. Read `ReceiveLinkSpeed` and `TransmitLinkSpeed`.
  - For duplex, use the WMI class `MSFT_NetAdapter` (`root\StandardCimv2`), properties `FullDuplex` and `Speed`.
  - Warn at 10 or 100 Mbps: "check the cable (Cat 5e or better) and the router port". Warn on half duplex.
  - Unknown on a failed read. Silent on Wi-Fi.
- **Undo:** none. Never change the adapter's Speed & Duplex.
- **Safety:** read-only.
- **Effort:** Small.

#### 4.2 Wi-Fi signal and band
- **Category:** Read-only check.
- **What it fixes:** ping spikes and jitter.
- **Impact:** Medium for Wi-Fi players.
- **Evidence:** Documented. SmallNetBuilder's "Wi-Fi Ping Spikes: Causes and Fixes":
  - Keep the signal "-65 dBm or stronger".
  - Background scans every 2 to 5 minutes, and as often as every 5 seconds near the roam threshold, cause spikes.
- **Detection:**
  - Use the Native Wifi API: `WlanOpenHandle`, `WlanEnumInterfaces`, then `WlanQueryInterface(wlan_intf_opcode_current_connection)` for `wlanSignalQuality`.
  - For RSSI in dBm and the channel frequency (2.4, 5 or 6 GHz), use `WlanGetNetworkBssList` for the connected BSSID.
  - Warn below -67 dBm, or when on 2.4 GHz while the same network is also seen on 5 GHz.
  - Unknown on any failed call. It never scans on its own: the BSS list is the cached one.
- **Undo:** none. The advice: move closer, use 5 or 6 GHz, or use a cable.
- **Safety:** read-only. WLAN AutoConfig is a service, and it's never touched.
- **Effort:** Small to Medium.

#### 4.3 Wi-Fi adapter power saving in the power plan
- **Category:** Reversible fix.
- **What it fixes:** ping jitter on laptops on battery, or on plans set to save power while plugged in.
- **Impact:** Situational. The evidence is Documented: it's the Power Options setting "Wireless Adapter Settings > Power Saving Mode" (subgroup `19cbb8fa-5279-450e-9fac-8a3d5fedd0c1`, setting `12bbebe6-58d6-4636-95bb-3217ef867c1a`). Windows' plugged-in default is Maximum Performance.
- **Detection:**
  - `PowerReadACValueIndex` and `PowerReadDCValueIndex` on the active scheme. The values are 0 (max performance) to 3 (max power saving).
  - Warn only when plugged in and the value isn't 0.
  - Unknown on a failed read.
- **Undo:**
  - `PowerWriteACValueIndex` to 0 on the active scheme, then `PowerSetActiveScheme` to apply it.
  - Backup the old index per scheme GUID in backup.json. Read-back with `PowerReadACValueIndex`.
  - Undo writes the old index back. The allowlist accepts only this one setting and values 0 to 3.
  - The battery value is left alone.
- **Safety:** not a service or the registry directly. It's the same kind of write as today's power plan fix.
- **Effort:** Small.

#### 4.4 Roaming aggressiveness: explain only
- **Category:** Read-only check.
- **What it fixes:** ping spikes from a desktop or laptop that keeps scanning for a "better" access point.
- **Impact:** Situational.
- **Evidence:** Documented. Intel's "Wi-Fi Roaming Aggressiveness Setting": the levels go Lowest to Highest, Medium is recommended, and Lowest scans only when the signal is very low.
- **Detection:**
  - Read the adapter's driver key under `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}\NNNN`. Match NNNN by `NetCfgInstanceId` to the connected interface's GUID.
  - The value is `RoamAggressiveness` on Intel. Other makers use other names, so the row is Unknown there.
  - Info only.
- **Undo:** no fix. It's an HKLM driver key, outside Undo's allowlist. Give steps: Device Manager > adapter > Advanced > Roaming Aggressiveness > Lowest, for a PC that doesn't move around.
- **Safety:** read-only.
- **Effort:** Small, for Intel only.

#### 4.5 Launcher downloading during a test
- **Category:** Results insight.
- **What it fixes:** ping spikes (bufferbloat) and stutter from disk writes.
- **Impact:** Medium. The evidence is Reasoned. The router-side cause is already in today's Wi-Fi tip ("turn on SQM or QoS").
- **Detection:**
  - Autopsy already finds the top disk user per snapshot. When that user is a known launcher (`steam.exe`, `steamwebhelper.exe`, `EpicGamesLauncher.exe`, `Battle.net.exe`, `EADesktop.exe`, `upc.exe`, `XboxPcApp.exe`) writing 5 MB/s or more, name it: "Steam was writing to disk, probably a download or update".
  - Add `\Network Interface(*)\Bytes Received/sec` through PDH to show whether the connection was busy too.
  - Windows Update's Delivery Optimization stays explain-only.
- **Undo:** none. The advice points to the launcher's own "pause downloads while playing" setting.
- **Safety:** read-only. It doesn't touch Windows Update.
- **Effort:** Small.

### 5. Hardware and thermal traps

#### 5.1 CPU held below its speed during a test
- **Category:** Results insight, plus a scan note.
- **What it fixes:** average fps and 1% lows on laptops and small desktops.
- **Impact:** Medium.
- **Evidence:** Documented.
  - Microsoft says event 37 from Kernel-Processor-Power is logged "when the hardware platform determines that the OS can't use some frequency range".
  - Intel says the cause is a "thermal limit, power limit, or current limit", and that "This message does not indicate a hardware issue."
- **Detection:**
  - During a test, PDH `\Processor Information(_Total)\% Performance Limit` and `% Processor Performance`, once a second, alongside the existing snapshots.
  - In Results: "Your CPU was held below its full speed for 34% of the test (heat or power limit)". Say it only when the limit is under 100 for 10% or more of the samples.
  - In the scan: count event 37 in the last 7 days. Use `EvtQuery` on the System channel with the query `*[System[Provider[@Name='Microsoft-Windows-Kernel-Processor-Power'] and (EventID=37)]]`.
  - Unknown when the counter or log can't be read.
- **Undo:** none. The advice covers cooling, the laptop's own performance mode and the charger. It never touches the BIOS.
- **Safety:** read-only. Reading the event log needs no admin for the System channel.
- **Effort:** Medium.

#### 5.2 Plugged in, but the battery still drained during a test
- **Category:** Results insight.
- **What it fixes:** average fps on gaming laptops with a weak or wrong charger, such as a USB-C charger on a laptop that needs a barrel plug.
- **Impact:** Situational, and High on those laptops. The evidence is Reasoned: when the charger can't cover the load, the battery makes up the gap and the laptop cuts power.
- **Detection:**
  - Use `GetSystemPowerStatus` and `IOCTL_BATTERY_QUERY_STATUS`. While `PowerState` has `BATTERY_POWER_ON_LINE` set, a negative `Rate` (mW) or a falling `Capacity` over the test means it's draining.
  - Say it only when it's on AC for the whole test and capacity fell by 2% or more.
  - Unknown when there's no battery or the IOCTL fails.
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small to Medium.

#### 5.3 Mismatched RAM sticks
- **Category:** Read-only check.
- **What it fixes:** average fps and 1% lows, when sticks of different sizes run partly in single channel ("flex mode").
- **Impact:** Situational. The evidence is Reasoned. The single-channel cost itself is already covered by today's "RAM channels" row.
- **Detection:** `Win32_PhysicalMemory` (already read). Flag different `Capacity` values, or a different `ConfiguredClockSpeed`, across sticks. Info only, with "two matching sticks" advice.
- **Undo:** none.
- **Safety:** read-only.
- **Effort:** Small.

#### 5.4 Graphics driver crashes (TDR) and WHEA errors
- **Category:** Read-only check.
- **What it fixes:** stability, plus hitches from an unstable overclock or memory profile.
- **Impact:** Situational. The evidence is Documented: Windows logs a display driver timeout and recovery as event 4101, and corrected hardware errors under WHEA-Logger.
- **Detection:** `EvtQuery` on the System channel in the last 7 days for:
  - Provider `Display`, event 4101.
  - Provider `Microsoft-Windows-WHEA-Logger`, events 17, 18 and 19.

  Show the count and the last date. Advice: "remove any overclock or try the RAM at default speed to test". FrameForge never changes these. Unknown on a failed read.
- **Undo:** none.
- **Safety:** read-only. It explains only, in keeping with the no overclocking and no XMP rule.
- **Effort:** Small, sharing the event-log reader with item 5.1.

#### 5.5 Intel Arc
- Resizable BAR on Arc is already handled.
- Arc's driver age needs `driver_place` to know Intel's driver page, which is local text only.
- Effort is Small. There's no new measured gain, so this is completeness, not a boost.

### 6. Game mode upgrades

#### 6.1 Pause flagged scheduled tasks while Gaming Mode is on
- **Category:** Game Mode upgrade. It depends on item 1.1.
- **What it fixes:** stutter from wake-ups.
- **Impact:** Situational. The evidence is Reasoned.
- **Undo:** the same as item 1.1, plus the existing crash-safe recovery mark. If FrameForge dies with tasks paused, the next start offers to turn them back on.
- **Safety:** only tasks the user ticked in item 1.1, never `\Microsoft\`, and never security products.
- **Effort:** Medium.

## Myths: the "do not add" list

| Tweak people share | Why FrameForge rejects it |
| --- | --- |
| Mass-disabling Windows services (SysMain, Search, Print Spooler and so on) | Breaks features, and the saving is tiny on any PC that can game. Services are off-limits under the house rules. |
| Turning off Defender or Windows Update | Off-limits under the house rules. It leaves the PC open to malware, and malware costs far more fps than a scan does. |
| HPET tweaks and `bcdedit /set useplatformclock true` or `disabledynamictick` | No consistent gain. The TimerBench author on overclockers.at says to test rather than assume, and doubts `disabledynamictick` helps "unless there's some sort of bug". Forcing HPET can make timing slower. The defaults are right. |
| Timer-resolution tools and "set timer to 0.5 ms" | Windows 10 2004 and later handle timer requests per process, and games ask for what they need. There's no measured gain on current Windows. |
| RAM cleaners on a timer | Already banned. Windows' standby list is a cache. Emptying it forces reloads, which can add stutter. FrameForge trims once, only when RAM is really tight. |
| TCPNoDelay and TcpAckFrequency ("disable Nagle") | Nagle only affects TCP. Most fast online shooters send game traffic over UDP, so these keys don't touch it. Reasoned; no published game test shows a gain. |
| NetworkThrottlingIndex and SystemResponsiveness edits | These tune the multimedia scheduler for audio and video playback. No published test shows a ping or fps change in games. |
| "Gaming DNS" for better ping | DNS only affects name lookups before you connect, not the game's ping once you're in. |
| Disabling Fullscreen Optimizations on every game | Outdated. Flip-model presentation and Optimizations for windowed games lower latency (Microsoft). Turning them off can add latency. Per game, only when a game misbehaves. |
| Debloat scripts that remove the Store, Xbox apps or Game Bar | Breaks Game Pass and Game Mode, and on dual-CCD X3D chips it breaks the core parking that keeps games on the cache CCD (already in the X3D rules). |
| Turning off Spectre and Meltdown mitigations | A security change. Off-limits under the house rules. |
| Disabling core parking everywhere | Modern Windows parks cores for a reason. On X3D chips, parking is what keeps games on the right CCD. |
| MSI-mode and interrupt-affinity registry edits | HKLM per-device keys, which can stop a device from starting. That's driver-level risk with no consistent measured gain. |
| Registry "FPS packs" | Unknown keys can't be checked, backed up or shown honestly. FrameForge only sets values it can explain and read back. |

## Top 5: biggest real-world difference

Ranked by how much it helps the PCs that have the problem, how often that happens, and how safe it is.

1. **Game library drives (item 2.1):** finds games on a hard drive. The measured load difference is up to about 8 times (PCWorld), and streaming stutter goes with it. Read-only, with Medium effort.
2. **CPU held below its speed (item 5.1):** turns "my laptop gets worse after 10 minutes" into a measured number, backed by Microsoft and Intel's own signal. Read-only, with Medium effort.
3. **Other GPU users and "started during your test" in Autopsy (items 1.4 and 1.2):** names the browser video, stream or updater that fought the game, right next to the hitch. It extends what Autopsy does well. Read-only, with Small effort.
4. **Wi-Fi signal and band, plus Ethernet link speed (items 4.2 and 4.1):** the most common causes of ping spikes that a PC can see, with documented thresholds and no false positives on a good link. Read-only, with Small effort.
5. **Third-party scheduled tasks audit (item 1.1):** the biggest new source of background wake-ups FrameForge doesn't see yet. Start read-only. The reversible "only back on" fix and the Gaming Mode pause (item 6.1) can come after.

Honourable mentions: Page file off (2.2) for crash-prone PCs, and the plugged-in battery drain (5.2) for gaming laptops.

## Sources

- Blur Busters, "New Windows Update Improves Mixed-Hz Multimonitor, With One Caveat": https://blurbusters.com/new-windows-update-fixes-mixed-hz-multimonitor/
- Tom's Hardware, "Windows 11 to Enhance Refresh Rate Support for Multi-Monitor Configs" (Jul 2023): https://www.tomshardware.com/news/windows-11-refresh-rate-multi-monitors
- Microsoft, "Event ID 37 Windows Kernel Processor Power": https://learn.microsoft.com/en-us/troubleshoot/windows-server/setup-upgrade-and-drivers/event-id-37-windows-kernel-processor-power
- Intel, event ID 37 troubleshooting: https://www.intel.com/content/www/us/en/support/articles/000090904.html
- Microsoft, "Introduction to the page file": https://learn.microsoft.com/windows/client-management/introduction-page-file
- Microsoft, "Use Auto HDR for better gaming in Windows": https://support.microsoft.com/en-US/Windows/Hardware/Display-Graphics/use-auto-hdr-for-better-gaming-in-windows
- Microsoft, "Optimizations for windowed games in Windows 11": https://support.microsoft.com/topic/3f006843-2c7e-4ed0-9a5e-f9389e535952
- Microsoft, "Notifications and Do Not Disturb in Windows": https://support.microsoft.com/en-us/help/4014934
- How-To Geek via Yahoo Tech, RGB software and microstutter (Nov 2025): https://tech.yahoo.com/gaming/articles/microstutter-games-rgb-software-might-160017246.html
- SmallNetBuilder, "Wi-Fi Ping Spikes: Causes and Fixes": https://www.smallnetbuilder.com/wireless/wireless-features/wi-fi-ping-spikes-causes-and-fixes/
- Intel, "Ethernet Link Speed Capped at 100 Mbps": https://www.intel.com/content/www/us/en/support/articles/000058908.html
- Intel, "Wi-Fi Roaming Aggressiveness Setting": https://www.intel.com/content/www/us/en/support/articles/000005546.html
- overclockers.at, "The HPET bug: what it is and what it isn't" (forum thread): https://www.overclockers.at/printable/number-crunching/the-hpet-bug-what-it-is-and-what-it-isnt_251222/page_3
- Microsoft, `IRegisteredTask::put_Enabled`: https://learn.microsoft.com/en-us/windows/win32/api/taskschd/nf-taskschd-iregisteredtask-put_enabled
- PCWorld, "The truth about PC gaming on SSDs vs HDDs, tested" (Feb 2025): https://www.pcworld.com/article/2612388/the-truth-about-pc-gaming-on-ssds-vs-hdds-tested.html
- Microsoft DirectX blog, "DirectStorage developer preview now available" (Jul 2021): https://devblogs.microsoft.com/directx/directstorage-developer-preview-now-available
- PC Gamer, Forspoken DirectStorage test (Jan 2023): https://www.pcgamer.com/forspoken-directstorage-on-test-contrary-to-reports-theres-no-gpu-performance-hit-on-an-rtx-4090
- TechPowerUp, Samsung 980 Pro 1 TB write test: https://www.techpowerup.com/review/samsung-980-pro-1-tb-ssd/6.html
- TechPowerUp, ADATA SX8200 Pro 1 TB write test: https://www.techpowerup.com/review/adata-sx8200-pro-1-tb/6.html
- Tom's Hardware, Starfield SSD use and traversal stutter (Sep 2023): https://www.tomshardware.com/news/badly-optimized-ssd-usage-starfield-traversial-stutter

Claims labelled Reasoned have no published test behind them. Each one should get a Compare two tests run on a real PC before FrameForge says it helps.
