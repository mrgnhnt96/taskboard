/* Content for the Needs you page. Strings are the longest plausible ones seen on the board. */
var ASKS = {
  roon: {
    id: 'T4120', project: 'roon-bridge', goal: 'Roon remote', title: 'Pick where the Roon bridge runs',
    age: '21h', since: '4:02 PM yesterday', old: true, act: 'Open new terminal',
    text: ['The bridge needs a machine that stays on and can see the Roon Core on the office network. Where should I put it?'],
    options: [
      { l: 'You point me at a RoonOS 3 box on the office network (ROCK/NUC, root ssh) and I install it there', d: 'Runs beside the Core with no extra hardware. Needs root ssh, which RoonOS 3 only opens in developer mode.' },
      { l: 'Raspberry Pi', d: 'The Pi 4 on the shelf. I set it up from scratch and run the bridge as a service.' },
      { l: 'Your Mac', d: 'Quickest to try, but the bridge stops whenever the Mac sleeps.' }
    ]
  },
  jira: {
    id: 'T4133', project: 'taskboard', goal: 'Jira desk', title: 'Map two Jira statuses to board columns',
    age: '5h', since: '12:40 PM', act: 'Open terminal',
    questions: [
      { q: 'Where does “In QA” go?', options: [
        { l: 'Review', d: 'Treat QA like PR review: the task waits and no agent runs.' },
        { l: 'Doing', d: 'Keep the task in progress until QA signs off.' } ] },
      { q: 'And “Blocked”?', options: [
        { l: 'Stopped', d: 'Shows under Stopped with Restart.' },
        { l: 'Later', d: 'Hidden until the ticket moves again.' } ] }
    ]
  },
  header: {
    id: 'T4140', project: 'taskboard', goal: 'Taskboard app fixes', title: 'Choose which pages get the shared header',
    age: '3h', since: '2:15 PM', act: 'Open new terminal', multi: true,
    text: ['Pick every page that should use the shared header with the project filter. I’ll leave the rest as they are.'],
    options: [
      { l: 'Goals', d: 'The filter sits above the goal list, as it does today.' },
      { l: 'Backlog', d: 'Replaces its own project picker.' },
      { l: 'Releases', d: 'Releases shows every project at once today.' },
      { l: 'Days', d: 'Would filter the day cards too.' }
    ]
  },
  move: {
    id: 'T4151', project: 'midna', title: 'Confirm a window for the database move',
    age: '2h', since: '3:20 PM', act: 'Open new terminal',
    text: ['The move takes the midna daemon offline for about 20 minutes, and every terminal loses its scrollback history while it runs. Tell me a time this week that works, and whether I should warn the other terminals first.']
  },
  tf: {
    id: 'T4160', project: 'taskboard-mobile', title: 'Name the TestFlight group for testers', age: '1h', since: '4:30 PM', act: 'Open new terminal',
    text: ['Testers need a group in App Store Connect. Which one should I make?'],
    options: [
      { l: 'Internal', d: 'Only the team. Builds go out with no Beta review.' },
      { l: 'Friends', d: 'Outside testers. Each build waits for Beta review, about a day.' }
    ]
  },
  push: {
    id: 'T4161', project: 'taskboard-mobile', title: 'Keep the push key in the keychain or a file', age: '48m', since: '4:42 PM', act: 'Open terminal',
    text: ['The push key signs every notification the daemon sends. Where should the daemon read it from?'],
    options: [
      { l: 'Keychain', d: 'Safer; the daemon asks for access once after each update.' },
      { l: 'File in ~/Development/important', d: 'Where the other keys live; no prompt.' }
    ]
  },
  first: {
    id: 'T4162', project: 'taskboard-mobile', title: 'Send the first build to everyone or a few', age: '12m', since: '5:18 PM', act: 'Open terminal',
    text: ['The build is ready. Who gets it first?'],
    options: [ { l: 'Everyone in the group' }, { l: 'Five testers first' } ]
  },
  steps: {
    id: 'T4170', project: 'taskboard', goal: 'Releases', title: 'Rename the release checklist steps',
    age: '9m', since: '5:21 PM', act: 'Open new terminal',
    text: [
      'The checklist on the release page still uses the old step names from the shell script: “tag”, “notes”, “upload”, “notarise” and “announce”. Two of them no longer match what happens: “upload” now also staples the notarisation ticket, and “announce” only posts to the Releases page, not to the channel.',
      'Should I rename the steps to say what they do now, or keep the names and add a line under each?'
    ],
    options: [
      { l: 'Rename them', d: 'Tag, Write notes, Upload and staple, Notarise, Post to Releases.' },
      { l: 'Keep the names', d: 'Add one line under each step saying what it does now.' },
      { l: 'Rename, and keep the old name in brackets for one release', d: 'Helps anyone reading old release notes; I drop the brackets after v0.42.' }
    ]
  }
};

/* goal: questions from one goal sit under it (L1) */
var SETS = {
  many: [
    { a: 'roon' }, { a: 'jira' }, { a: 'header' }, { a: 'move' },
    { goal: 'Mobile app: release flow', project: 'taskboard-mobile', kids: ['tf', 'push', 'first'] },
    { a: 'steps' }
  ],
  several: [ { a: 'roon' }, { a: 'header' }, { a: 'move' } ],
  one: [ { a: 'roon' } ]
};

var GROUPS = {
  decide: {
    title: 'Decide', rows: [
      { id: 'T4169', project: 'taskboard', goal: 'Taskboard app fixes', title: 'Design: Days cards in any size', tag: 'Design ready', tone: 'review', btn: 'Approve', age: '2h', body: 'design' },
      { goal: 'Release lines', project: 'taskboard', isGoal: true, tag: '3 found', tone: 'needs', btn: 'Make all 3 into tasks', age: '4h', kids: [
        { id: 'I212', title: 'Release page shows the wrong tag for hotfixes', tag: 'Issue', tone: 'quiet', btns: ['Make it a task', 'Won’t do'], age: '4h', issue: true },
        { id: 'I214', title: 'Release notes repeat a line when two PRs share a title', tag: 'Issue', tone: 'quiet', btns: ['Make it a task', 'Won’t do'], age: '4h', issue: true },
        { id: 'I215', title: 'The “Open on GitHub” link opens the draft, not the release', tag: 'Issue', tone: 'quiet', btns: ['Make it a task', 'Won’t do'], age: '3h', issue: true }
      ] },
      { id: 'A88', project: 'taskboard', title: 'Jira sign-in expired', tag: 'Can’t sync', tone: 'fail', btn: 'Talk it over', age: '3h', body: 'alert', alert: true }
    ]
  },
  todo: {
    title: 'Your to-dos', rows: [
      { id: 'T4155', project: 'taskboard-mobile', goal: 'Mobile app: release flow', title: 'Add the App Store key to the build machine', tag: 'To do', tone: 'needs', btn: 'Done', age: '1d', body: 'note', human: true },
      { id: 'T4158', project: 'midna', title: 'Ask Sam for the office VPN config', tag: 'Waiting on Sam · Dec 16', tone: 'quiet', btn: 'Done', age: '2d', body: 'note', human: true }
    ]
  },
  stopped: {
    title: 'Stopped', rows: [
      { goal: 'Release lines', project: 'taskboard', isGoal: true, tag: '2 missed', tone: 'fail', holds: 'Holds the goal', btn: 'Restart both', age: '6h', kids: [
        { id: 'T4101', title: 'Link each release to its real tag', tag: 'Failed checks', tone: 'fail', btn: 'Restart', age: '6h', stopped: true },
        { id: 'T4102', title: 'Show hotfix releases on their own line', tag: 'Stopped', tone: 'quiet', btn: 'Restart', age: '5h', stopped: true }
      ] },
      { id: 'T4098', project: 'taskboard', goal: 'Jira desk', title: 'Retry the Jira sync after a rate limit', tag: 'Looks finished', tone: 'done', btn: 'Mark done', age: '8h', stopped: true },
      { id: 'T4093', project: 'roon-bridge', goal: 'Roon remote', title: 'Find the Roon Core from the bridge', tag: 'Couldn’t start', tone: 'fail', btn: 'Try again', age: '1d', stopped: true }
    ]
  }
};
/* which groups show per state */
var GROUPS_IN = { many: ['decide', 'todo', 'stopped'], several: ['decide', 'todo'], one: ['todo'], empty: ['todo'] };

var IDEAS = [
  { id: 'I301', tone: 'Asks you', title: 'Let a goal finish on a date, not only when its tasks are done', age: '1h' },
  { id: 'I298', tone: 'Ready', title: 'Group the Days page by project when more than one ran', age: '5h' },
  { id: 'I290', tone: 'Ready', title: 'Show a release’s download count on its line', age: '2d' }
];
var LATER = [
  { id: 'T4110', title: 'Pick a colour for paused goals', when: 'Back at 6:00 PM' },
  { id: 'T4126', title: 'Decide if Days keeps 30 days or 90', when: 'Back when G41 finishes' },
  { id: 'T4131', title: 'Approve the new widget sizes', when: 'Tomorrow' },
  { id: 'I286', title: 'Ask the board to explain a skipped task', when: 'Until you’re back' }
];
var HANDLED = [
  { id: 'T4119', title: 'Retry the failed notarisation once', what: 'Answered: Retry once' },
  { id: 'T4117', title: 'Split the Jira desk into two tasks', what: 'Answered: Split by project' },
  { id: 'T4112', title: 'Use the shared button for Approve', what: 'Answered: Yes' },
  { id: 'T4108', title: 'Close the stale lens review', what: 'Closed it' },
  { id: 'T4104', title: 'Keep the 12-hour clock on Days', what: 'Answered: Keep it' },
  { id: 'T4099', title: 'Skip the flaky snapshot test this run', what: 'Answered: Skip once' },
  { id: 'T4095', title: 'Rename “Backlog” filters to match Goals', what: 'Answered: Rename' },
  { id: 'T4090', title: 'Restart the release task after CI', what: 'Restarted it' },
  { id: 'T4086', title: 'Pick a name for the widget', what: 'Answered: Today' },
  { id: 'T4081', title: 'Merge the Days fix before the release', what: 'Answered: Merge first' },
  { id: 'T4077', title: 'Ignore the lint warning in fmt.rs', what: 'Answered: Ignore' },
  { id: 'T4070', title: 'Turn off owner review for this repo', what: 'Answered: Off' }
];
var TODAY = [
  { k: 'Agent time today', v: '6h 40m' },
  { k: 'Done today', v: '9' },
  { k: 'PRs opened', v: '4' },
  { k: 'Saved this week', v: '11h' }
];
var GOALS = [ ['G41', 'Taskboard app fixes'], ['G44', 'Mobile app: release flow'], ['G39', 'Releases'], ['G38', 'Roon remote'] ];
