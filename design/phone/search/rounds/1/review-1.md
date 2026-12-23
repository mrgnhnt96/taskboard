## Verdict

iOS, compact touch. I reviewed the canvas build with real mouse, wheel, key and touch input, plus its code. Most of it was at 393×852, with spot checks at 320×568, 375×667, 430×932, 667×375 and 852×393, 200% text, dark mode and seven data states.

First impression: the screens read as organised. Blurred, Goals shows its title, the filter line, the list and the dock in the right order. Releases now sits quietly on the filter line, and the round makes the dock simpler. Search opens in one tap from every screen I opened, and the way back restores the query and scroll position.

Counts: 0 catastrophes, 1 major, 6 minor. Five findings are caused by this round, one was already there, and one is mostly this round's.

The top problem is contrast: the Search placeholder, the only text that says what can be searched, fails WCAG AA in light and dark (R1). The one that most undercuts the owner's request is R2: on pages inside, Search moves to the top-right corner, out of thumb reach.

## Findings

### R1 · 3 Major · Search placeholder is too faint in light and dark
- **Element:** Search › search field › placeholder “Goals, tasks, backlog, ideas”, at 393×852 before typing, light and dark
- **Evidence:** Confirmed
- **Problem:** Already there: the field's style came with the approved goals part, though this round wrote the words and put Search on every screen. The placeholder measures 3.89:1 in light (#757575 on #e9ecf0) and 3.18:1 in dark (#757575 on #232932). It is the only visible text that says what search covers. The browser's default grey is showing in both schemes, so no theme colour is applied.
- **Principle:** Text contrast of at least 4.5:1 [WCAG-1.4.3]
- **Fix:** Set `::placeholder { color: var(--color-on-surface-variant); opacity: 1 }` on the search field, so it follows the scheme. Check that it reaches 4.5:1 on the field's fill. In light, #5f6368 or darker passes on #e9ecf0. In dark, #9aa3b0 or lighter passes on #232932.

### R2 · 2 Minor · Search jumps to the top-right corner on pages inside
- **Element:** Goal, Task and Release (seen), and Question, Idea and Backlog item (from code) › top bar › Search, all sizes
- **Evidence:** Confirmed
- **Problem:** Caused by this round. On main screens Search is a 60×60 circle at the bottom, next to New. On every page inside it becomes a 44×44 plain icon in the top-right corner, the hardest place to reach one-handed. The owner asked for search “within reach at all times”; it is one tap away, but not in reach. On Goal and Task it also sits 8 px from “Stop all” or “Stop”, so a hurried reach can hit the wrong one.
- **Principle:** Frequent actions belong in the lower half, away from destructive ones [mobile:HOOBER-13] [mobile:PARHI]; same control, same place [NNG-H4]
- **Fix:** Keep Search at the bottom right on pages inside. Where there is an action bar (Pause / See the design, Open the build / Cut again), add a 52×52 Search circle at its right end, in the dock's white style. Where there is no bar, as on Task, float the same 60×60 circle in the dock's position. Then remove the icon from the top bar, which leaves Stop alone there.

### R3 · 2 Minor · A Mac picked in Search also filters the screen you go back to
- **Element:** Search › Macs pill and “Search every Mac”, then Back to Goals, at 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. I opened Search from Goals, narrowed it to Mac mini and went back. Goals was then filtered to Mac mini and at a different scroll position (101, not the 300 I left it at). Someone narrowing one search loses their place and may think goals are missing. In the code, “Search every Mac” also clears the project filter chosen on Goals. Goals' project filter isn't applied in Search either, and nothing says so.
- **Principle:** User control and freedom [NNG-H3]; visibility of system status [NNG-H1]
- **Fix:** Give Search its own Mac choice. Start it from the current filter, change only the results, and drop it on Back. “Search every Mac” should set that local choice to All Macs and leave the app's Mac and project filters alone. Goals then comes back with the same filter and scroll position.

### R4 · 2 Minor · Searching for a release version is a dead end
- **Element:** Search › nothing found, with “v1.3.0” typed, opened from the v1.3.0 release page at 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Search is now on Releases and on each release page, but it can't find releases. Typing “v1.3.0” while v1.3.0 exists gives only “Nothing matches “v1.3.0””. That reads as if the release doesn't exist, and there is nothing to tap. Releases also lost its tab, so the only ways to it are the Goals filter line and an alert.
- **Principle:** Help users recognise and recover from errors [NNG-H9]; no dead ends [NNG-H3]
- **Fix:** When nothing matches, add one row under the message: the tag icon, “Releases” and a chevron, opening the Releases page. Show it at least when the query looks like a version (`v?` then digits and dots) or when Search was opened from Releases. If the phone already holds the releases list, match versions in it and show a Releases group instead.

### R5 · 2 Minor · “Show more” stops working after 24 results
- **Element:** Search › Tasks group › “Show more”, with “a” typed at 393×852
- **Evidence:** Confirmed
- **Problem:** Caused by this round. The first tap opens a group from 4 rows to 24. With more than 24 matches the button stays, but tapping it again changes nothing: the page stayed at 36 rows and focus fell to the page body. Later matches can't be reached except by typing more, although the board returns up to 100 per kind.
- **Principle:** Visibility of system status [NNG-H1]; focus order [WCAG-2.4.3]
- **Fix:** Let each tap add 24 rows until the board's 100 are shown, then remove the button. Move focus to the first new row each time, as the first tap already does.

### R6 · 2 Minor · Notices push every result under the keyboard in landscape
- **Element:** Search › notice above the results, at 667×375: “Away, no Tailscale” at 100% text, and one Mac unreachable at 200% text
- **Evidence:** Confirmed
- **Problem:** Caused by this round. With the keyboard up, the notice fills all the space between the field and the keys, so no result shows while typing. It looks as if the search found nothing. “You're away from your Macs' network, so nothing can be sent” also takes up space for something that doesn't matter while searching.
- **Principle:** Visibility of system status [NNG-H1]; short heights must leave room for content [WCAG-1.4.10]
- **Fix:** On Search, when the height is under 480, place the notice after the results, or shrink it to one 44 px line: “Results from 9:12 PM” with “Try again” at the right end. Leave Tailscale setup to the main screens. At least one full result row should show above the keyboard.

### R7 · 2 Minor · Results arriving aren't announced to VoiceOver
- **Element:** Search › results area, while typing
- **Evidence:** Confirmed
- **Problem:** Caused by this round. Results replace each other on every keystroke while focus stays in the field. With results showing, the only live regions were the unreachable-Mac notice and an unrelated “Working” label. A VoiceOver user hears “Nothing matches” but gets no sign when something is found.
- **Principle:** Status messages [WCAG-4.1.3]
- **Fix:** Add one visually hidden `role="status"` element that stays in the page. About 500 ms after typing stops, set it to the groups shown, such as “Results in goals, tasks and backlog”. The board gives no total, so don't announce one. In the iOS app, post the same text as an accessibility announcement.

## What works

- The way back holds up. From a goal, to Search, to a task and back, the query and scroll position were kept, and a second Back returned to the goal at the same scroll position.
- Search opens with the field focused and the keyboard up. Recent searches show before typing, and results are grouped by kind with state, project and Mac on each row.
- Releases has a quiet place that still says “1 failed” when it matters. The lock screen alert opens the failed release, and Back leads to Releases and then Goals.
- The dock adapts well. It becomes a side column in landscape, and the tabs get their own row at 200% text. No control was lost in the views I opened, down to 320 wide. The New menu keeps focus inside and returns it on Esc.

## Not checked

- Which searches docs/PHONE-API.md can't do yet: the brief asks the design to say so, and I didn't find it in the canvas. It may be in the reply that came with the design.
- Real VoiceOver output, a real iPhone, the real iOS keyboard, haptics and motion. The canvas draws its own keyboard.
- Stubs: “Try again” only shows a toast, and there is no real network or search delay.
- Whether Stop and Stop all ask before stopping. This affects how much their closeness to Search matters (R2).
- The Question, Idea, Backlog and Backlog item screens weren't opened. What R2 says about three of them comes from the code.
- States not looked at: one Mac only, results found, offline, no permission and calm. Loading, nothing found, nothing to show and long text were seen on Search at 393×852 only.
- 430×932 was checked only on Goals with long text, and 932×430 not at all. Dark mode was checked on Goals and Search only.
- The composition audit ran on Goals at 393×852 only. The largest and smallest sizes were judged from screenshots.
- Contrast of icons and focus rings wasn't measured. The search field's fill is close to the page colour, but its magnifier icon and focus ring mark it as a field.
- The approved content of Needs me, Goals, Ideas and Releases was out of scope. I saw no problem there worth naming.
- One reviewer finds only some of the problems. A second reviewer or a short usability test would find more [NNG-HE].
