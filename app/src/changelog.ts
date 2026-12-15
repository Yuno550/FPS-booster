// Made by scripts/changelog.mjs from CHANGELOG.md. Don't edit by hand.
import type { ChangelogVersion } from './types.js';

export const changelog: ChangelogVersion[] = [
  {
    "version": "0.1.0-beta.5.2",
    "date": "2026-12-15",
    "summary": "A small housekeeping patch for beta 5. Updates no longer leave their downloaded installer behind on your PC.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "No new features in this patch; this release focuses on the update clean-up below.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Tidier updates:",
                  "bold": true
                },
                {
                  "text": " when TweakHawk starts, it deletes the installers that earlier in-app updates left in the Windows temp folder (about 4.5 MB each). It only removes TweakHawk's own update installers, and a file still in use is left for the next start.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Update leftovers:",
                  "bold": true
                },
                {
                  "text": " each in-app update used to leave its downloaded installer in the temp folder, so the space slowly added up over many updates.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Installers left by updates before this version are removed once you're on this version, on its next start.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The 20 translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.5.1",
    "date": "2026-12-15",
    "summary": "A small UI polish patch for beta 5. It stops the app window from sliding sideways while scrolling and hides the bright grey Windows scrollbar across the app.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "No new features in this patch; this release focuses on the scroll and scrollbar fixes below.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Hidden scrollbars:",
                  "bold": true
                },
                {
                  "text": " the grey Windows scrollbar is hidden across the sidebar and main area, while mouse wheel, trackpad and keyboard scrolling keep working.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "No sideways drift:",
                  "bold": true
                },
                {
                  "text": " locked horizontal scrolling and sideways overscroll on the page, sidebar and main area so the window no longer slides left or right while scrolling.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The 20 translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.5",
    "date": "2026-12-15",
    "summary": "The fifth beta. TweakHawk now speaks 21 languages and has a new look: a darker carbon-graphite design with amber accents, a grouped sidebar and a short launch animation. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "21 languages:",
                  "bold": true
                },
                {
                  "text": " pick one in ",
                  "bold": false
                },
                {
                  "text": "Settings > General > Language",
                  "bold": true
                },
                {
                  "text": ". Each language shows its name in its own script, from English, Español and Deutsch to العربية, हिन्दी, 日本語 and 中文. Your choice is kept after a restart, and numbers and dates follow it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Right to left:",
                  "bold": true
                },
                {
                  "text": " Arabic and Urdu mirror the whole app. Any line that isn't translated yet shows in English.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "New look:",
                  "bold": true
                },
                {
                  "text": " a darker carbon-graphite design with Hawk Amber accents, with text contrast that meets WCAG AA.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Grouped sidebar:",
                  "bold": true
                },
                {
                  "text": " the 12 tabs are grouped into ",
                  "bold": false
                },
                {
                  "text": "Optimize",
                  "bold": true
                },
                {
                  "text": ", ",
                  "bold": false
                },
                {
                  "text": "Inspect",
                  "bold": true
                },
                {
                  "text": " and ",
                  "bold": false
                },
                {
                  "text": "System",
                  "bold": true
                },
                {
                  "text": ", with the tools you need often kept at the bottom.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Launch animation:",
                  "bold": true
                },
                {
                  "text": " a short TweakHawk logo animation with a Welcome line when the app opens. It's shorter and calmer with ",
                  "bold": false
                },
                {
                  "text": "Reduce motion",
                  "bold": true
                },
                {
                  "text": " on.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Apply plan score:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": " shows the PC score you'd get after applying your picks, and a note about the backup it makes first.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Safety cards:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "Settings > History",
                  "bold": true
                },
                {
                  "text": " shows three cards, ",
                  "bold": false
                },
                {
                  "text": "Full rollback",
                  "bold": true
                },
                {
                  "text": ", ",
                  "bold": false
                },
                {
                  "text": "System protection",
                  "bold": true
                },
                {
                  "text": " and ",
                  "bold": false
                },
                {
                  "text": "Offline failsafe",
                  "bold": true
                },
                {
                  "text": ", that explain how Undo, restore points and the recovery kit keep your PC safe.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Game strip corner preview:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "Settings > Display",
                  "bold": true
                },
                {
                  "text": " shows where the game strip will sit as you pick a corner.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Home and the status bar now say ",
                  "bold": false
                },
                {
                  "text": "Windows Game Mode",
                  "bold": true
                },
                {
                  "text": " for Windows' own setting and ",
                  "bold": false
                },
                {
                  "text": "Game mode",
                  "bold": true
                },
                {
                  "text": " for TweakHawk's, so the two aren't mixed up. The Windows fix is called ",
                  "bold": false
                },
                {
                  "text": "Turn on Windows Game Mode",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Long labels wrap instead of being cut off in narrow windows, and ",
                  "bold": false
                },
                {
                  "text": "Undo everything",
                  "bold": true
                },
                {
                  "text": " stays in view in short windows.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": " no longer promises more points than the room left to 100.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The 20 new translations haven't been checked by native speakers yet. If a line reads oddly in your language, please report it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.4",
    "date": "2026-12-13",
    "summary": "The fourth beta. It adds read-only explainers for crashes, wake-ups and Storage Sense, a health line for each game profile, and Medal and Xbox Game Bar in the overlay check. None of the new checks change anything on your PC. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Recent crashes:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "System Status",
                  "bold": true
                },
                {
                  "text": " lists recent app and game crashes from Windows' logs in plain words, and says so when a log couldn't be read. Read only.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "What woke this PC:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "Settings > This PC",
                  "bold": true
                },
                {
                  "text": " shows what last woke the PC from sleep and which devices are allowed to wake it. Read only.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Storage Sense:",
                  "bold": true
                },
                {
                  "text": " ",
                  "bold": false
                },
                {
                  "text": "Settings > This PC",
                  "bold": true
                },
                {
                  "text": " shows whether Windows' automatic clean-up is on, how often it runs, and what it does with the Recycle Bin and Downloads, including when a policy manages it. Read only.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Game health line:",
                  "bold": true
                },
                {
                  "text": " each saved game in ",
                  "bold": false
                },
                {
                  "text": "Game profiles",
                  "bold": true
                },
                {
                  "text": " shows three checks: Windows Game Mode, whether Windows has the running game in Efficiency Mode, and any compatibility flags set for it, for your account or for all users. Read only, with no buttons. A check that Windows won't answer shows ",
                  "bold": false
                },
                {
                  "text": "Couldn't verify",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Medal and Xbox Game Bar",
                  "bold": true
                },
                {
                  "text": " are now part of the game overlay check, next to Steam, Discord, NVIDIA, AMD, Overwolf and RTSS. Game Bar counts as on only while Game Bar itself runs. When TweakHawk can't tell, it says ",
                  "bold": false
                },
                {
                  "text": "Couldn't verify",
                  "bold": true
                },
                {
                  "text": " instead of guessing.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Rescanning after ",
                  "bold": false
                },
                {
                  "text": "Apply",
                  "bold": true
                },
                {
                  "text": " or ",
                  "bold": false
                },
                {
                  "text": "Undo",
                  "bold": true
                },
                {
                  "text": " keeps the fixes, apps and tasks you ticked. Anything new that the scan finds stays unticked until you look at it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Screen off after 5 minutes on battery",
                  "bold": true
                },
                {
                  "text": " moved to the Moderate group, so it isn't ticked by default.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Cleaner layout on ",
                  "bold": false
                },
                {
                  "text": "This PC",
                  "bold": true
                },
                {
                  "text": ", the crash list, ",
                  "bold": false
                },
                {
                  "text": "Look",
                  "bold": true
                },
                {
                  "text": ", the wake card and ",
                  "bold": false
                },
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": ": section headings show again, long text wraps in a narrow window, and crash times show in your local time.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Esc",
                  "bold": true
                },
                {
                  "text": " now closes the ",
                  "bold": false
                },
                {
                  "text": "Undo everything?",
                  "bold": true
                },
                {
                  "text": " banner and puts the keyboard focus back.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The restart or sign-out reminder after ",
                  "bold": false
                },
                {
                  "text": "Apply",
                  "bold": true
                },
                {
                  "text": " now shows only when a fix really needs it, not after changing the screen-off time.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The automated play-test in GitHub Actions no longer fails now and then because of animation timing.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Medal's settings file format isn't documented, so Medal often shows ",
                  "bold": false
                },
                {
                  "text": "Couldn't verify",
                  "bold": true
                },
                {
                  "text": ". Medal and Game Bar haven't been checked on a real install yet.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game health line hasn't been checked with real games, real anti-cheat or real all-users compatibility flags yet. If one of the two flag lists can't be read but the other has flags, it shows ",
                  "bold": false
                },
                {
                  "text": "Flags set",
                  "bold": true
                },
                {
                  "text": " without saying that one list failed.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.3",
    "date": "2026-12-13",
    "summary": "The third beta. The game strip now gets out of the way by itself while a game with strict anti-cheat runs. Like the earlier betas, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The game strip hides during anti-cheat games:",
                  "bold": true
                },
                {
                  "text": " while one of these games runs, the strip hides by itself and comes back when the game closes: Valorant, League of Legends, Fortnite, CS2 with FACEIT, Apex Legends, Rust, Dead by Daylight, Elden Ring, PUBG, Rainbow Six Siege, Escape from Tarkov, Destiny 2, DayZ, Arma 3 and Call of Duty. You no longer need to turn it off by hand first.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The game strip setting in ",
                  "bold": false
                },
                {
                  "text": "Settings",
                  "bold": true
                },
                {
                  "text": " now says that the strip hides itself during anti-cheat games and names a few of them.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The game strip now shows and hides without taking focus away from the game or app you're using.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "If Windows fails to show or hide the game strip, TweakHawk tries again half a second later instead of leaving it in the wrong state.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The auto-hide has been checked only with test programs that use the anti-cheat names, not with a real anti-cheat game yet.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Laptops with two batteries and PCs on a UPS haven't been tested with the battery card.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Esc",
                  "bold": true
                },
                {
                  "text": " doesn't close the ",
                  "bold": false
                },
                {
                  "text": "Undo everything?",
                  "bold": true
                },
                {
                  "text": " banner yet.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.2",
    "date": "2026-12-13",
    "summary": "The second beta. It adds a game strip, a Look page and a laptop battery card, and polishes the design. Like beta.1, it passes its tests on Windows in GitHub Actions but hasn't been run on many real gaming PCs yet.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Game strip:",
                  "bold": true
                },
                {
                  "text": " a small see-through bar with CPU, GPU and RAM use that sits over games in windowed or borderless fullscreen. Clicks pass through it to the game, and it never touches the game itself: no hooks, no drivers. It's off until you turn it on in ",
                  "bold": false
                },
                {
                  "text": "Settings",
                  "bold": true
                },
                {
                  "text": ", where you also pick its corner.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Look:",
                  "bold": true
                },
                {
                  "text": " a new page with six Windows appearance switches: dark mode, taskbar on the left, accent colour on the taskbar, hide the search box, hide the Task view button, and show file extensions. Each one changes only your own Windows account (no administrator), is backed up first and read back after, and has its own ",
                  "bold": false
                },
                {
                  "text": "Undo",
                  "bold": true
                },
                {
                  "text": ". ",
                  "bold": false
                },
                {
                  "text": "Undo everything",
                  "bold": true
                },
                {
                  "text": " covers them too.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Battery health",
                  "bold": true
                },
                {
                  "text": " on ",
                  "bold": false
                },
                {
                  "text": "This PC",
                  "bold": true
                },
                {
                  "text": ": on a laptop, what the battery holds when full now against when it was new, its health and its charge cycles, plus the screen and sleep times of the power plan in use. Read only. A desktop says there's no battery.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Screen off after 5 minutes on battery:",
                  "bold": true
                },
                {
                  "text": " an optional fix on ",
                  "bold": false
                },
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": ", offered when the screen stays on longer than that on battery (or never turns off). It changes only the on-battery screen time, never sleep and never the plugged-in time, and ",
                  "bold": false
                },
                {
                  "text": "Undo",
                  "bold": true
                },
                {
                  "text": " puts the old time back.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Better text contrast, so links and notes are easier to read.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "In a narrow window, the pages fold into a ",
                  "bold": false
                },
                {
                  "text": "Menu",
                  "bold": true
                },
                {
                  "text": " button. ",
                  "bold": false
                },
                {
                  "text": "Esc",
                  "bold": true
                },
                {
                  "text": " closes it, as well as the guide, the welcome screen and the Apply question.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "See fix",
                  "bold": true
                },
                {
                  "text": " on Home, USB ports and the battery card jumps straight to the right row on ",
                  "bold": false
                },
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Settings > History",
                  "bold": true
                },
                {
                  "text": " and ",
                  "bold": false
                },
                {
                  "text": "This PC",
                  "bold": true
                },
                {
                  "text": " no longer show their name twice at the top. Screen readers still hear the section name.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The game strip doesn't show over games in exclusive fullscreen.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The Look and battery changes have been tested on sample data and in GitHub Actions, not yet on many real PCs.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The installer still isn't code-signed, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Only English for now.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  },
  {
    "version": "0.1.0-beta.1",
    "date": "2026-12-13",
    "summary": "The first public build of TweakHawk. It's a beta: it passes its tests on Windows in GitHub Actions, but it hasn't been run on many real gaming PCs yet.",
    "sections": [
      {
        "kind": "new",
        "groups": [
          {
            "title": "Check your PC (read only)",
            "items": [
              [
                {
                  "text": "Check my PC",
                  "bold": true
                },
                {
                  "text": " looks at the power plan, Game Mode, Game Bar capture, startup apps, background apps, temp files, disk space and SSD TRIM, screen refresh rate, GPU driver age, RAM speed and channels, and more, and gives a score out of 100.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Each setting shows ",
                  "bold": false
                },
                {
                  "text": "On",
                  "bold": true
                },
                {
                  "text": ", ",
                  "bold": false
                },
                {
                  "text": "Off",
                  "bold": true
                },
                {
                  "text": " or ",
                  "bold": false
                },
                {
                  "text": "Couldn't verify",
                  "bold": true
                },
                {
                  "text": ", with a ",
                  "bold": false
                },
                {
                  "text": "How we checked",
                  "bold": true
                },
                {
                  "text": " note. A setting Windows didn't report is never guessed as Off, and you can ignore a check you don't care about.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Hardware checks: whether your screen is plugged into the graphics card, the card's PCIe lanes, Resizable BAR, RAM left at its default speed, your screen's top refresh rate and variable refresh, and Memory Integrity (shown, never changed).",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Knows whether it's on a desktop, a laptop or a gaming laptop, and whether there's a graphics card, and gives advice that fits.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "A background noise list shows what's running besides Windows and what can wake up while you play.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "USB hub power saving:",
                  "bold": true
                },
                {
                  "text": " the ",
                  "bold": false
                },
                {
                  "text": "USB ports",
                  "bold": true
                },
                {
                  "text": " tab shows whether Windows may turn off each USB hub your mouse, keyboard or receiver is on. On a desktop, an optional fix (needs admin) unticks Device Manager's power box on just those hubs, named first, and Undo ticks it again. Laptops only see it, so sleep and battery stay as they are.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Where it finds OneDrive, a tip says how to unlink and uninstall it yourself in Windows Settings if you don't use it. An ",
                  "bold": false
                },
                {
                  "text": "Open Installed Apps",
                  "bold": true
                },
                {
                  "text": " button opens that Settings page, and only that page. TweakHawk never uninstalls it or touches your files.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Preinstalled apps:",
                  "bold": true
                },
                {
                  "text": " the background noise list names preinstalled Store apps many people never open, like Phone Link, Clipchamp and Microsoft News, says what each one does and shows the RAM it uses right now. Remove one yourself with ",
                  "bold": false
                },
                {
                  "text": "Open Installed Apps",
                  "bold": true
                },
                {
                  "text": ": TweakHawk never removes apps, and Windows Security, the Store, Gaming Services, the Xbox app and graphics driver panels are never listed.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Xbox mode:",
                  "bold": true
                },
                {
                  "text": " says whether your Windows version can have Xbox mode, the full screen view for playing with a controller, and where to find it. TweakHawk never turns hidden Windows features on or off.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Anti-cheat ready check:",
                  "bold": true
                },
                {
                  "text": " for FACEIT, Riot Vanguard, Battlefield 6 and Call of Duty, a read-only row says whether TPM 2.0, Secure Boot, VBS, Memory Integrity and IOMMU are ready, with where to turn on anything that's off. It costs no points and never tells you to turn a protection off.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Fix it, only with your OK",
            "items": [
              [
                {
                  "text": "Every fix is labelled Safe, Optional or Advanced. Advanced fixes are never picked for you.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "What will this change?",
                  "bold": true
                },
                {
                  "text": " previews every value a fix or preset touches before anything changes.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Every change saves the old value first, is read back from Windows, and comes back with ",
                  "bold": false
                },
                {
                  "text": "Undo all",
                  "bold": true
                },
                {
                  "text": ". ",
                  "bold": false
                },
                {
                  "text": "Settings > History",
                  "bold": true
                },
                {
                  "text": " lists each change, with ",
                  "bold": false
                },
                {
                  "text": "Put back",
                  "bold": true
                },
                {
                  "text": " for one change at a time.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Optional Windows restore point before fixes.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Fixes include the power plan, Game Mode, Game Bar capture, startup apps, Widgets, Windows tips and ads, mouse acceleration, USB selective suspend, Wi-Fi power saving, Fast Startup, hibernation and the Ultimate Performance plan (both desktops only), Accessibility shortcut hotkeys, the older Copilot sidebar, Recall snapshots, and sharing Windows updates with other PCs.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Three optional RAM fixes: keep noisy preinstalled Store apps from running in the background (Windows 11 Pro and up; apps already on the PC's blocked list stay), stop Edge and Chrome running after you close them, and stop Windows reopening apps after you sign in.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Clean up",
                  "bold": true
                },
                {
                  "text": " removes old temp files, crash dumps and game launcher caches. These can't be undone, so they're never picked for you.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "GPU shader caches aren't junk:",
                  "bold": true
                },
                {
                  "text": " games keep their built shaders there so they don't stutter building them again, so they're not on Clean up. ",
                  "bold": false
                },
                {
                  "text": "Reset GPU shader caches",
                  "bold": true
                },
                {
                  "text": " is an Advanced fix that waits for a second box naming the size, for a cache that went bad.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Recovery Kit:",
                  "bold": true
                },
                {
                  "text": " export a folder with a copy of your backup and a double-click Undo script.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Graphics",
            "items": [
              [
                {
                  "text": "Graphics mode",
                  "bold": true
                },
                {
                  "text": " presets (Most fps, Balanced, Best looks) for NVIDIA and AMD cards, with their own backup and Undo.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Driver panel:",
                  "bold": true
                },
                {
                  "text": " the NVIDIA and AMD driver settings that matter most for games, changed one at a time, each with ",
                  "bold": false
                },
                {
                  "text": "Put back",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Game profiles",
                  "bold": true
                },
                {
                  "text": " turn a preset on when a game starts and off when it closes. On laptops with two GPUs, a profile can make Windows run that game on the graphics card.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Measure, don't guess",
            "items": [
              [
                {
                  "text": "fps test",
                  "bold": true
                },
                {
                  "text": " with Intel's free PresentMon: average fps, 1% and 0.1% lows, and stutter spikes.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Compare two tests:",
                  "bold": true
                },
                {
                  "text": " says ",
                  "bold": false
                },
                {
                  "text": "Keep",
                  "bold": true
                },
                {
                  "text": " only when the gain is beyond run-to-run noise, and otherwise offers ",
                  "bold": false
                },
                {
                  "text": "Revert",
                  "bold": true
                },
                {
                  "text": " for just the changes made between the tests.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Stutter Autopsy",
                  "bold": true
                },
                {
                  "text": " lists what was going on near each hitch, such as heat, video memory or a busy app.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "New graphics driver:",
                  "bold": true
                },
                {
                  "text": " a test on a new driver says the first runs rebuild shaders and can hitch, so run it twice and judge the second. When nothing else lined up with its hitches, Stutter Autopsy says they were likely shader compiling.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Shader tips:",
                  "bold": true
                },
                {
                  "text": " the scan points NVIDIA users to Shader Cache Size in the driver panel and the NVIDIA App's Auto Shader Compilation, and AMD users to Advanced Shader Delivery in the Xbox app.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "What held fps back",
                  "bold": true
                },
                {
                  "text": " says whether the graphics card or the CPU was the likely limit.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Honest fps:",
                  "bold": true
                },
                {
                  "text": " with frame generation on (DLSS Frame Generation, AMD AFMF or Intel XeFG), much of the fps count is frames the game never made. Where PresentMon marks them, the fps test shows the fps the game made itself next to the fps on screen. Otherwise, frames that alternate the way frame generation does get a \"likely on\" note.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Frame generation tip:",
                  "bold": true
                },
                {
                  "text": " below about 60 real fps (40 for XeFG), the test says frame generation adds input lag you can feel.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Input lag and the screen:",
                  "bold": true
                },
                {
                  "text": " the fps test shows the input lag PresentMon measured from your mouse and keys to the screen, NVIDIA Reflex PC latency where the game reports it, and the fps and 1% low that reached the screen. When Windows passed most frames through its slower composed path, it says how to get the faster one.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Fair comparisons:",
                  "bold": true
                },
                {
                  "text": " Compare and ",
                  "bold": false
                },
                {
                  "text": "Keep",
                  "bold": true
                },
                {
                  "text": " or ",
                  "bold": false
                },
                {
                  "text": "Revert",
                  "bold": true
                },
                {
                  "text": " won't score a test with frame generation against one without it, since the made-up frames would look like a gain. With it on in both, they judge the fps the game made itself, and a gain that comes with clearly worse input lag gets ",
                  "bold": false
                },
                {
                  "text": "Revert",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Straight to the screen:",
                  "bold": true
                },
                {
                  "text": " each fps test says what share of frames went straight to the screen and not through Windows' compositor, which adds lag, and Compare shows the change between two tests in points.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Did a Windows update slow my game?",
                  "bold": true
                },
                {
                  "text": " Each fps test saves the Windows build and the newest update Windows lists. When Windows changed between two tests of a game and nothing TweakHawk sets did, Compare says so, names updates players reported slowdowns with, and points to a newer graphics driver and Microsoft's release health page. TweakHawk never pauses or removes updates.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Cool and quiet:",
                  "bold": true
                },
                {
                  "text": " from your own tests, finds the lowest fps cap that kept a game as smooth as uncapped, and how much cooler and less busy the graphics card ran, or suggests a cap to try. You set the cap in the game or the graphics app. TweakHawk sets none.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "While you play",
            "items": [
              [
                {
                  "text": "Game mode:",
                  "bold": true
                },
                {
                  "text": " one switch for the fastest power plan, with launchers and cloud sync apps running in Windows' efficiency mode. Everything goes back when you turn it off. If TweakHawk closed during Game mode, it offers to put things back the next time it opens.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "While a game with a profile runs, TweakHawk stops its own readings and animations so it costs next to nothing.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "My saved good setup",
                  "bold": true
                },
                {
                  "text": " (Drift Guard): tells you when Windows Update or a driver install changes a setting back, and can restore it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Optional start with Windows, a tray icon, and shareable game profiles.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Background apps tab:",
                  "bold": true
                },
                {
                  "text": " what Chrome, Edge, Discord, Steam, Spotify and Wallpaper Engine cost right now, updated every 2 seconds. Chrome's Memory Saver, Edge's sleeping tabs, and graphics acceleration off for Chrome, Edge or Discord behind a second confirm, each backed up with its own Undo. Steps for what lives inside Discord, Steam and Spotify. It never closes these apps.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Stop Wallpaper Engine while you play:",
                  "bold": true
                },
                {
                  "text": " an optional Game mode switch that runs Wallpaper Engine's own stop command when Game mode turns on, freeing its memory and graphics card, and starts it again when Game mode turns off, only if TweakHawk stopped it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "System Status tab:",
                  "bold": true
                },
                {
                  "text": " live cards for health, CPU, graphics card, memory, drives and network, with a 60 second line for each, and the top 15 programs by memory, CPU or name, marked Windows, overlay, background or preinstalled. It only reads, and it pauses in Gaming Mode and while the window is hidden.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Storage",
            "items": [
              [
                {
                  "text": "Storage Map tab:",
                  "bold": true
                },
                {
                  "text": " scan a drive and see what fills it as a ranked list and a map of tiles coloured by games, caches, media and Windows. Hover a tile for its size and share, click a folder to go in, and use the trail to go back.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The scan only reads, can be stopped, and skips links and junctions, so nothing is counted twice. ",
                  "bold": false
                },
                {
                  "text": "Look closer",
                  "bold": true
                },
                {
                  "text": " reads a folder the first scan went past. ",
                  "bold": false
                },
                {
                  "text": "Open in File Explorer",
                  "bold": true
                },
                {
                  "text": " shows a folder or file; the map never deletes anything.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "SSD health:",
                  "bold": true
                },
                {
                  "text": " temperature, wear and media errors from Windows' own storage counters, with no driver. A value Windows doesn't give shows as Unknown. Check my PC gets a 0-point row that warns at 70°C or more, 85% wear or more, or any media errors, and the drives show a health badge.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Clean up hero:",
                  "bold": true
                },
                {
                  "text": " the Clean up card now opens on how much is ready to review, with a ring, and the full checklist folds out under it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Old installers:",
                  "bold": true
                },
                {
                  "text": " setup files (.exe, .msi, .iso) in the top of your Downloads folder that are older than 14 days. None is ticked to begin with, each has ",
                  "bold": false
                },
                {
                  "text": "Open in File Explorer",
                  "bold": true
                },
                {
                  "text": ", and ticked files go to the Recycle Bin after you say yes, so you can put them back.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Updates",
            "items": [
              [
                {
                  "text": "Auto-update:",
                  "bold": true
                },
                {
                  "text": " TweakHawk can check GitHub for a newer version, show what changed, and install it when you press ",
                  "bold": false
                },
                {
                  "text": "Update now",
                  "bold": true
                },
                {
                  "text": ". Every download must carry TweakHawk's signature, or it's thrown away. It checks once a day when it starts, and you can turn that off in ",
                  "bold": false
                },
                {
                  "text": "Settings > Updates and what's new",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "What's new:",
                  "bold": true
                },
                {
                  "text": " the same settings page lists every version's new features, bug fixes and quality of life changes, and TweakHawk points you to it after an update.",
                  "bold": false
                }
              ]
            ]
          },
          {
            "title": "Safety",
            "items": [
              [
                {
                  "text": "Works offline, with no account, no ads, no telemetry and no kernel drivers. The only time it goes online is the update check, which asks GitHub for the newest version and sends nothing about your PC.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Never touches Windows Defender or other security features, Windows services, the BIOS, overclocking, or XMP and EXPO, and never turns off Windows Update.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Never closes your apps and never claims an fps gain it hasn't measured.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "FACEIT and PawnIO:",
                  "bold": true
                },
                {
                  "text": " when FACEIT and LibreHardwareMonitor or FanControl are both on the PC, a read-only row says FACEIT has blocked the PawnIO driver those apps use. TweakHawk never changes or removes them.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "fps-booster.ps1, the PowerShell version, shares the same backup, so either one can undo the other's fixes.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Copy my report",
                  "bold": true
                },
                {
                  "text": " makes a bug report with your PC type, parts and check results, without your PC's name.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "qol",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "A new look, midnight and gold:",
                  "bold": true
                },
                {
                  "text": " TweakHawk now wears a deep midnight navy with gold buttons, in place of black and cyan. The PC score on ",
                  "bold": false
                },
                {
                  "text": "Home",
                  "bold": true
                },
                {
                  "text": " is drawn as the hawk's amber eye. It blinks every few seconds, and its pupil narrows and opens while a check runs (both hold still with ",
                  "bold": false
                },
                {
                  "text": "Reduce motion",
                  "bold": true
                },
                {
                  "text": " on or a game running). Windows High Contrast shows a plain ring. The logo's bolt is gold too.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Home",
                  "bold": true
                },
                {
                  "text": " shows the five biggest problems first and folds the rest behind ",
                  "bold": false
                },
                {
                  "text": "Show more",
                  "bold": true
                },
                {
                  "text": ", so it stays short.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Fixes",
                  "bold": true
                },
                {
                  "text": " has a search box and filters. A picked fix hidden by the search still runs, and Fixes says so.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Where TweakHawk names OneDrive, it says how to unlink and uninstall it yourself, with a button that opens ",
                  "bold": false
                },
                {
                  "text": "Settings > Apps > Installed apps",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Reduce motion",
                  "bold": true
                },
                {
                  "text": " in Settings (or Windows' own animation setting) stops the moving lights.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Smoother feel:",
                  "bold": true
                },
                {
                  "text": " screens fade in fast, the lit sidebar tab slides, rows come in one after another after a check, bars and the score ease to new values, and switches, buttons and cards respond with a small spring or lift. It's all short and light on the graphics card, and it stops with ",
                  "bold": false
                },
                {
                  "text": "Reduce motion",
                  "bold": true
                },
                {
                  "text": ", Windows' animation setting, or while a game runs.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "After an update, Home offers ",
                  "bold": false
                },
                {
                  "text": "See what's new",
                  "bold": true
                },
                {
                  "text": " once.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Guide:",
                  "bold": true
                },
                {
                  "text": " a short, step-by-step guide to using TweakHawk, from the welcome screen, the ",
                  "bold": false
                },
                {
                  "text": "Guide",
                  "bold": true
                },
                {
                  "text": " button in the sidebar, or ",
                  "bold": false
                },
                {
                  "text": "Settings > General",
                  "bold": true
                },
                {
                  "text": ". Its second step sets up a ",
                  "bold": false
                },
                {
                  "text": "safety point",
                  "bold": true
                },
                {
                  "text": " (a Windows restore point and the recovery kit) before you change anything.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "fixed",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "Reset GPU shader caches:",
                  "bold": true
                },
                {
                  "text": " TweakHawk itself now checks the size you said yes to and deletes nothing if the caches grew since. The reset also finds the cache newer NVIDIA drivers keep in AppData\\LocalLow, and AMD's DxcCache and VkCache, and a yes from an older scan no longer carries over.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Background CPU:",
                  "bold": true
                },
                {
                  "text": " Windows Update, Defender and installer parts are no longer named as apps to close, and TweakHawk's own helper programs and its window no longer count as background noise or as Widgets.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Power plan:",
                  "bold": true
                },
                {
                  "text": " a fast plan with a non-English name, or one from Process Lasso or your PC maker, no longer reads as slow and no longer gets a fix that switches it down. Laptops and PCs with a battery are never switched to Ultimate Performance.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "RAM speed:",
                  "bold": true
                },
                {
                  "text": " RAM at its default speed only loses points when TweakHawk can see it's rated faster.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Startup apps:",
                  "bold": true
                },
                {
                  "text": " apps whose names only start like a safe one (ZoomIt, Teamspeak, Steam Deck Tools and others) are no longer ticked for you, and more security suites (Trend Micro, F-Secure, G DATA, Emsisoft, Comodo, ZoneAlarm, CrowdStrike, SentinelOne) are never offered.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Stutter Autopsy",
                  "bold": true
                },
                {
                  "text": " and ",
                  "bold": false
                },
                {
                  "text": "Results",
                  "bold": true
                },
                {
                  "text": " now count stutter the same way.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Restore point, powercfg and other Windows tools:",
                  "bold": true
                },
                {
                  "text": " TweakHawk stops waiting if one hangs, instead of staying busy.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "USB ports",
                  "bold": true
                },
                {
                  "text": " tab refreshes after a fix changes hub power. ",
                  "bold": false
                },
                {
                  "text": "Restore setup",
                  "bold": true
                },
                {
                  "text": " shows result chips and the Keep or Undo banner like Apply. Results history counts only fixes, not graphics settings, and its score matches the Home ring.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The guide window scrolls on short screens, and ",
                  "bold": false
                },
                {
                  "text": "Undo",
                  "bold": true
                },
                {
                  "text": " on the banner keeps its notice when something couldn't be put back.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Clean up:",
                  "bold": true
                },
                {
                  "text": " temp files, Windows' Temp folder, launcher caches, shader caches and crash dumps no longer say \"Deleted 0 files\" or show up in History as deleted when nothing was old enough. They now say there was nothing to delete, and if old files were there but all were in use, it's listed as a problem instead of a success.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Script:",
                  "bold": true
                },
                {
                  "text": " on PowerShell 7 it now says to use Windows PowerShell instead of a false \"app is busy\", ",
                  "bold": false
                },
                {
                  "text": "-Undo -ScanOnly",
                  "bold": true
                },
                {
                  "text": " is refused instead of running Undo, and Turkish Windows' own scheduled tasks are recognised.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Settings tab:",
                  "bold": true
                },
                {
                  "text": " pressing ",
                  "bold": false
                },
                {
                  "text": "Settings",
                  "bold": true
                },
                {
                  "text": " after the ",
                  "bold": false
                },
                {
                  "text": "History",
                  "bold": true
                },
                {
                  "text": " or ",
                  "bold": false
                },
                {
                  "text": "This PC",
                  "bold": true
                },
                {
                  "text": " tab now opens Settings, instead of staying on that tab. Each of those tabs also starts at the top and has its own window title.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Undo",
                  "bold": true
                },
                {
                  "text": " on the banner after Apply (and ",
                  "bold": false
                },
                {
                  "text": "Revert",
                  "bold": true
                },
                {
                  "text": " after an fps test) now puts back every changed fix, not just the first 20.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Settings > History",
                  "bold": true
                },
                {
                  "text": " says \"Partly applied, use Undo\" when a fix stopped partway, instead of \"nothing changed\".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Recycle Bin:",
                  "bold": true
                },
                {
                  "text": " emptying it now also stops if the bin got smaller since you said yes, since a restored file and a new one could swap places.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "AMD frame cap:",
                  "bold": true
                },
                {
                  "text": " an older cap left in place no longer counts as your new cap taking effect.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "USB hub power saving:",
                  "bold": true
                },
                {
                  "text": " if Windows hangs while changing the hubs, TweakHawk stops waiting after a minute instead of staying busy until restart.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Script:",
                  "bold": true
                },
                {
                  "text": " the Store background apps fix works again, laptops below their rated RAM speed get a note instead of BIOS steps, PCs that don't list RAM sticks no longer get a single channel warning, and legacy BIOS mode is detected for the Secure Boot row.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Recovery Kit:",
                  "bold": true
                },
                {
                  "text": " after ",
                  "bold": false
                },
                {
                  "text": "Undo all",
                  "bold": true
                },
                {
                  "text": ", an older kit copy is used up. Its Undo-TweakHawk.cmd now says so and changes nothing, instead of putting old values over settings you changed since.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Old FrameForge copy:",
                  "bold": true
                },
                {
                  "text": " opening TweakHawk while an older FrameForge copy is still running now says so and doesn't start a second copy, so the two never change the same settings at once.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Backups:",
                  "bold": true
                },
                {
                  "text": " a setting Windows wouldn't let TweakHawk or the script read first is now left alone, instead of being saved as \"wasn't there\" (which Undo would have deleted). The script also backs up Delivery Optimization's setting correctly now.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Delivery Optimization:",
                  "bold": true
                },
                {
                  "text": " TweakHawk now reads and sets the ",
                  "bold": false
                },
                {
                  "text": "Allow downloads from other PCs",
                  "bold": true
                },
                {
                  "text": " switch where Windows Settings really keeps it (the Network Service account), not a place Windows never uses. The check needs TweakHawk running as administrator to read it, and says so.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Undoing from the Recovery Kit no longer writes your PC's name into the kit's backup copy.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Built-in Intel Arc graphics on laptops is no longer treated as an Arc graphics card, and the newer built-in Arc B370 and B390 are recognised.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Exporting the Recovery Kit works when OneDrive syncs your Documents folder, and still refuses a folder that a link or junction points somewhere else.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The Copilot and Recall fixes now say that Undo needs administrator too, and Undo tells you how to finish when it couldn't put them back.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Clearer wording in ",
                  "bold": false
                },
                {
                  "text": "Settings > History",
                  "bold": true
                },
                {
                  "text": ".",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Background CPU:",
                  "bold": true
                },
                {
                  "text": " a busy Windows part, like Defender or Search, is no longer named as an app to close. It shows as a note to let it finish, and the score doesn't drop for it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "USB selective suspend",
                  "bold": true
                },
                {
                  "text": " and ",
                  "bold": false
                },
                {
                  "text": "Wi-Fi power saving",
                  "bold": true
                },
                {
                  "text": " now also change the power plan Game mode switches to, so the fix still holds while Game mode is on. Undo puts both plans back.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Game overlays:",
                  "bold": true
                },
                {
                  "text": " Steam reads as Off only when every Steam account on the PC has its overlay off. A Steam folder left over from an uninstall no longer counts, and a row the running apps couldn't be read for says so instead of reading as fine.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "RGB and device apps:",
                  "bold": true
                },
                {
                  "text": " one suite running several programs (like Armoury Crate) now counts once.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "RAM:",
                  "bold": true
                },
                {
                  "text": " when Windows lists no memory sizes, the row says Couldn't verify instead of showing 0 GB.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The fps test no longer shows a red PresentMon notice every time the app opens. Only ",
                  "bold": false
                },
                {
                  "text": "Check again",
                  "bold": true
                },
                {
                  "text": " says what it found.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The script now skips fixes that need administrator when it isn't running as one, and says ",
                  "bold": false
                },
                {
                  "text": "Nothing changed",
                  "bold": true
                },
                {
                  "text": " when a setting was already right.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      },
      {
        "kind": "limits",
        "groups": [
          {
            "title": "",
            "items": [
              [
                {
                  "text": "The installer isn't code-signed yet, so Windows SmartScreen warns about it. Check the download against SHA256SUMS.txt before running it.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Auto-update needs a published GitHub release that the app can reach. Until the first one, ",
                  "bold": false
                },
                {
                  "text": "Check now",
                  "bold": true
                },
                {
                  "text": " says no update was found.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Only English for now.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Some frame generation, like NVIDIA Smooth Motion, may not show in PresentMon at all, so the fps test can't split it out. \"Likely on\" is a guess from the frame pattern.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Windows lets only admins read the TPM, so without admin the anti-cheat row says ",
                  "bold": false
                },
                {
                  "text": "Couldn't verify",
                  "bold": true
                },
                {
                  "text": " for TPM 2.0.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "The update named on an fps test is the newest one Windows lists, which can be a .NET update and not the one that changed Windows. The Windows build is what Compare goes by.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Keep or Revert won't judge two tests from different Windows builds, since the update may explain the change.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Discord's hardware acceleration can only change while Discord is fully closed, because Discord writes its settings file back when it quits. TweakHawk never closes it for you.",
                  "bold": false
                }
              ],
              [
                {
                  "text": "Chrome and Edge say they're managed by your organization while one of their Background apps policies is set. Undo removes it.",
                  "bold": false
                }
              ]
            ]
          }
        ]
      }
    ]
  }
];
