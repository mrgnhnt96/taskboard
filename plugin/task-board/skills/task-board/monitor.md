# A Midna monitor and the board's task tabs

Read this when you watch other terminals under a Midna monitor grant (`midna skill monitor`) and one of them is a task tab: a terminal the board runs a task in. The board already moves most of them along by itself, so a monitor that acts on its own here works against it: it answers questions the owner should see, nudges terminals the board is about to nudge, and closes terminals that still have work parked in them.

## Ask the board first

Before you act on any tab, run `tb monitor advise <id>` with the Midna session id from the note (or `tb monitor advise T<n>` for a task). For a note's permission prompt or approval line, pass the item's `n_` id instead: a prompt gets its tab's advice, and an approval gets advice about the approval itself, not about the state of the tab that asked (a tab mid-turn can still ask for an approval that needs an answer). It only reads. It prints the task, the state its terminal is in and the one thing to do, with the exact command when there is one; `--json` gives the same as `{item, session, task, state, action, why, text, command, prompt}`. Do what it says and nothing more:

- **leave**: do nothing with the tab. The board, the owner or the agent itself has it.
- **nudge**: send the text it gives, once: `midna queue add --session <id> "<text>"` (the `command` it prints).
- **approve**: approve that one prompt or approval once, as the `command` it prints says; for a prompt, only while `midna read <id> --screen` still shows the prompt it gives. Never for longer than once.
- **close**: close the tab with the `command` it prints (`midna close <id>`). It's only given for an idle tab whose task is handed in and whose PR waits on review or CI, with no PR visit on in it.
- **own judgment**: you decide, in the owner's place. On a tab that isn't a task's, it's the owner's own terminal: leave it open and never close or nudge it; for anything else there, your own rules and the owner's `monitor-rules.md` decide. On a task tab's permission prompt the board didn't approve, answer it as the owner would: read the whole command (a long one runs past the top of the screen, so read back with `midna read <id> --lines 200`), approve it once if it's safe by your rules and `monitor-rules.md` (the advice gives the line), else leave it for the owner. Never deny it, and never approve for longer than once.

When the board is down (`tb` can't reach it), treat every tab whose name starts with `T<number> ` or `TB ` as **leave**.

## The board's monitor tab, or your own

`tb monitor start` opens the board's own monitor tab (`TB Monitor`) and asks the owner for its Midna grant (scope all, until the end of work hours): Midna puts the ask on their Needs you, since only they grant. Once the ask (or the grant) runs past the time it was for, the board asks again by itself, and Midna withdraws the old ask; `tb monitor start` asks again at once. `tb monitor status` says whether the tab is open, its grant live or its ask lapsed; `tb monitor stop` closes it. A tab the owner granted themselves follows this same file, with no board tab needed: the board keeps one line in Midna's monitor rules (`midna monitor rules`) telling every monitor to run `tb monitor advise` on a task tab first, so Midna's briefing carries it. If the owner takes that line out or rewords it, the board leaves it that way.

Whichever tab you are, the board reads what you do to a task tab from Midna's events (an answer through your grant, a key or text you send, a message you queue, a terminal you close) and shows each in the owner's Handled for you, by monitor. A nudge still in the queue can be pulled back from there; the rest already happened, so get it right the first time.

## What each state gets

| The task tab is | What a monitor does | Why |
|---|---|---|
| working (a turn is running) | leave | The agent is busy; the board checks on long turns itself. |
| waiting on background work it started | leave | Its own commands or agents are still running. |
| on a question to the owner (Question or Needs you on the board, a design waiting for approval, Claude's question picker) | leave | The board screens questions against the owner's rules and sends the answer back. Never answer one yourself. |
| on a permission prompt | approve once when the board's verdict says so; own judgment when its screener left it or it has no verdict; leave when the safety rules keep it the owner's | The board reads the prompt against the owner's rules and `monitor-rules.md`. Approve means approve once. When its screener doesn't approve (it reads only the screen, so a long command can look unreadable to it), you answer in the owner's place, with its why to weigh. Told to leave while it's still reading, end your turn: the board queues you a note to ask it again once its verdict is in. A secret, a grant longer than once or a human-only Midna action stays the owner's. Never deny a task tab's prompt: a denial stops the agent mid-step with nothing telling the board why. |
| waiting: `tb wait-for` (Waiting on the board), `tb wait-until`, or in code review | leave | The board brings the conversation back when the wait is over. |
| handed in, idle, its PR in review or CI | close | Nothing needs the tab, and kept open it holds back other work. The board brings the work back in a new tab when the PR has news. A tab a PR visit (a fix, a rebase, review comments) is still on in is left: the board closes it once the visit ends. |
| idle at its prompt after a turn that asked nothing and handed nothing in | leave | The board reads the turn after a while and nudges it once (submit if finished, carry on if it stopped short). Each nudge shows in Handled for you. A second stop goes to the owner. |
| stopped on a passing Claude API error (overloaded, server error, rate limit) | nudge, once | Nothing else carries it on. Words: `Carry on with T<n> where you left off: the last turn stopped on an API error.` A second stop on the same error within 30 minutes is the owner's. |
| stopped on a usage limit, or offline | leave | Claude Code carries on at the reset; Midna resumes it when the network is back. |
| stopped on a login or account error | leave | Only the owner can fix it. |
| done (handed in, merged, failed) | leave | The board closes idle task terminals itself, after a checkpoint. |
| lost (the board lost its terminal, or it couldn't start) | leave | The board retries on its own, then puts it on the owner's Needs you. |
| a board tab with no task (`TB …`: planning, a talk, the Jira desk) | leave | The board runs it. |
| an approval to force-close a task tab (`close --force`), whoever asks | approve once when its task is over (done, failed or dropped); leave when it's still on | A task that's over needs nothing its tab still runs, and the board brings the work back in a new tab when its PR has news. A task still on would lose work the board carries on, so the owner decides. Any other approval is your own judgment in the owner's place; Midna refuses what your grant may not answer. |

## Never, on a task tab

- Close it (`midna close`) unless the advice says **close**. The board's idle close owns that: it saves a checkpoint first, keeps the task's worktree and reopens the conversation when there's news for it. Closing it yourself loses that.
- Answer its questions, pick an option in its question picker, or type into it anything but the nudge text the board gave.
- Deny its prompts, approve one for longer than once, or approve one the advice says to leave.
- Nudge it when the advice says **leave**, even when it has sat idle a long time.
