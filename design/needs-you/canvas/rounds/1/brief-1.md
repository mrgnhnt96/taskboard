Review a UI design with the ultrahand review method. Don't edit any files.

Design: /Users/mrgnhnt96/Development/rust/taskboard/design/needs-you/canvas/index.html, an ultrahand canvas build. Drive it with
/Users/mrgnhnt96/.claude/plugins/cache/mrgnhnt96/ultrahand/0.18.0/shared/input/drive.mjs. Put screenshots under /Users/mrgnhnt96/Development/rust/taskboard/design/needs-you/canvas/rounds/1/shots/.
Platform and sizes: macOS desktop app (GPUI), presets laptop-hd, laptop-125, macbook, desktop-fhd, desktop-qhd, snap-half, browser, plus the check app-min 900 × 560; limits 900 × 560 to 2560 × 1440. States: default (Many waiting), several, one, empty, loading, down.
Screens: one screen, "Needs you" (the app window: sidebar and the Needs you page). The canvas dock, size handles, state picker, scheme and text-scale toggles are review chrome, not part of the app.
Project records: /Users/mrgnhnt96/Development/rust/taskboard/design/LESSONS.md. Theme source (no THEME.md): /Users/mrgnhnt96/Development/rust/taskboard/crates/taskboard-app/src/ui/theme.rs. Today's page: /Users/mrgnhnt96/Development/rust/taskboard/crates/taskboard-app/src/ui/home.rs, ui/home/view.rs, ui/home/groups.rs. Screenshot of today's page: /Users/mrgnhnt96/Library/Application Support/com.mrgnhnt.midna/images/726016517000-954f8885fc99fea1-up.png
This round's request, in the user's words: "This orange background is pretty tough to read. And the layout feels pretty old, I dont like it much" — and the task: "drop the orange card background with orange body text, and give the page a fresh layout. What the screenshot shows, for the designer: every card is filled brown-orange, so nothing stands out among 8; the question often repeats its options as a list right above the option buttons that say the same; option buttons have different widths, so their descriptions don't line up, and a long one is cut off; Open new terminal, Later and More repeat on every card. Keep every action a card has today (answer options, Open new terminal, Later, More, fold). Cover one, several and many waiting, long questions, long option labels, a question with no options, and the page's other sections so they match."
Scope: the whole design.
Still open from the last round: none.

Return the review method's report: verdict, findings with ID, severity, element, evidence,
problem, principle and fix, then what you couldn't check. Mark each finding "caused by
this round" or "already there". Name any problem outside the scope that you happened to
see, but don't go looking for one.
