# Phone API, version 1

What an iPhone paired with this Mac may ask the daemon, and what the daemon sends it. The daemon and the iPhone app are
both built from this file and tested against the JSON in [`phone-api/`](phone-api/). [API.md](API.md) has the routes
this one reuses; anything not listed here doesn't exist for a phone.

- **Same network first.** The phone connects straight to the Mac over the local network. Tailscale is an optional second
  way in, for when the phone is anywhere else.
- **Separate listeners.** Phones never reach the main API, which stays on localhost.
- **Every request is signed** by a key that never leaves the phone. Actions that start work or cut a release carry a
  second signature, from a key that needs Face ID.
- **Fixed list.** A route, or a body field, that isn't in this file is refused.
- **No polling.** The app reads when a screen opens, then follows the event stream. With the app closed, the Mac pushes.
- **Nothing that can grow is sent whole.** Lists come in pages, long text in parts.
- **Nothing waits on the phone.** An action that fails is shown as failed. Anything set for later is held by the Mac.

Paths below leave out the `/tasks/api` prefix unless they start with `/tasks/`. JSON is UTF-8. Times are ISO 8601 UTC
unless a field says it's local to the Mac. "Base64url" always means without padding.

## Reaching a Mac

There are two ways in. Both lead to the same routes, with the same signing, Face ID keys, errors and event ids.

| Way in | Address | How the app knows it's the Mac |
|---|---|---|
| Local network | `https://<private IP address>:<port>`, served by the daemon on the Mac's private addresses only, never a public one | The certificate is the one it [pinned](#the-certificate) when pairing |
| Tailscale, optional | `https://<machine>.<tailnet>.ts.net[:port]`, from `tailscale serve` on the tailnet only (never funnel), in front of a listener on localhost | iOS's usual certificate checks |

Phone access is off until it's turned on in the Mac app, and that opens the local network only. Tailscale is a setting
of its own there, also off at first, that needs phone access on. When Tailscale fails, the local network keeps working.

Being on the same network grants nothing. A device that isn't paired can only ask to pair, with a code the Mac is
showing.

### Which addresses each build takes

| Daemon | Listens on | Key types it takes |
|---|---|---|
| A release: on a Mac, signed with a team's certificate; on Windows, a release build | The local network, and localhost for `tailscale serve` while Tailscale is on | `secure_enclave` |
| Any other (a throwaway or development daemon) | `http://localhost:<port>` only, or `https://localhost:<port>` with its own certificate when it's started that way. It never opens a network address, uses Bonjour or changes `tailscale serve` | `secure_enclave`, `software` |

The daemon decides which it is by itself (`apporigin::Trust::released`), never from config: on a Mac from its own signature
at launch, on Windows, where Taskboard isn't signed, from how it was compiled.

"The Mac" in this contract is the computer Taskboard runs on, a Windows PC included. Its fields and headers keep `mac` in
their names there.

The app refuses any other address, wherever it came from:

- **`local_url`** is `https` with a port and an IP address in `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`,
  `169.254.0.0/16` or `fc00::/7`. A debug build also takes `localhost` and `127.0.0.1`, with `http` or `https`.
- **`away_url`** is `https` with a host ending in `.ts.net`.

### The certificate

The daemon makes one self-signed certificate (P-256) and keeps it in its data folder with its Mac id. If either is lost,
both are made again and phones have to pair again. It serves TLS 1.3 with it.

The fingerprint is the SHA-256 of the certificate's DER bytes, base64url (43 characters). The app gets it from the
pairing link, never from the network, and keeps it with the Mac's keys. On the local network the app compares the
server's certificate with it and checks nothing else: not the name, the dates or who issued it. A server with another
certificate isn't the Mac, so the app sends it nothing and goes on looking.

### Finding the Mac again

The Mac's address changes when it joins another network or its router gives it a new one. While phone access is on, a
released daemon advertises itself over Bonjour:

| Part | Value |
|---|---|
| Service | `_taskboard._tcp` in `local.` |
| Instance name | The Mac id. Bonjour may add a number to it, so the app reads the record instead |
| TXT record | `v=1`, `mac=<mac id>`, `cert=<fingerprint>` |

The app takes an instance whose `mac` and `cert` are both the ones it saved. Anyone on the network can advertise those,
so it's only a hint of where to look. The certificate check on connecting is the proof. The app resolves the instance to
an IP address that passes the `local_url` rule above, and saves it once it has connected.

### Which way the app uses

1. The app tries the saved `local_url` and looks over Bonjour at the same time.
2. If neither connects within 2 seconds, or both fail sooner, it tries `away_url`, if it has one.
3. While it's on Tailscale it goes on listening for the Mac over Bonjour, and moves back once a local connection works.

It starts again from step 1 whenever the phone's network changes, without waiting for the old connection to time out.

**Moving loses nothing.** Event ids belong to the daemon, not to a connection. The app opens the stream on the new
address with its `Last-Event-ID`, gets what it missed and drops the old one. Used nonces and `request_id`s count on both
ways in.

An action goes to the address the stream is on. If that address doesn't connect, nothing was sent, so the app takes the
steps above and then sends it. If the connection drops after sending, the app doesn't send it again by itself: it shows
the failure with Retry, which has the same `request_id` on either address.

### When the Mac can't be reached

The app keeps showing what it last read from that Mac, with its buttons off. Other Macs go on as usual. It says why, by
the first of these that fits:

| Reason | When | What it says |
|---|---|---|
| `away` | The phone isn't on any local network, or it's on another one than the Mac's saved `local_url` is on, and there's no `away_url` | The Mac answers only on its own network because Tailscale isn't set up, with how to set it up |
| `no_permission` | iOS says the app may not use the local network, and Tailscale is off or didn't connect | The iPhone's local network permission is off, with a way to Settings |
| `not_found` | The phone is on the Mac's network, the Mac isn't found, and there's no `away_url` | The Mac is asleep or off, or this network keeps devices apart, with how to set Tailscale up |
| `no_answer` | There is an `away_url`, and neither way in connects | The Mac is asleep or off, or Tailscale is disconnected on the phone or the Mac |

Pushes come through Apple, so they still arrive in every one of these. The owner can read the notification, and a tap
opens the item from what the push and the saved copy hold, with its buttons off and the reason shown. An answer from the
notification fails and [says so](#answering-from-the-notification). Nothing is kept to send later.

### What the app declares

Since iOS 17 an app can't connect to an IP address unless it declares it. `Info.plist` needs:

- `NSLocalNetworkUsageDescription`, and `NSBonjourServices` with `_taskboard._tcp`. iOS asks for the permission the
  first time the app looks for a Mac, so that happens in the foreground, while connecting the first one.
- In `NSAppTransportSecurity`, `NSAllowsLocalNetworking`, and the five address ranges above in `NSExceptionDomains`.

### Telling Macs apart

Each daemon makes a random Mac id (`mac_…`) once and keeps it in its data folder. The name and the address can change;
the id doesn't. Refs (`T12`, `G3`) repeat between Macs, so the app keys everything it stores by Mac id and ref.

The app makes a new pair of keys for each Mac. The Mac id is part of what's signed, so a request made for one Mac is
refused by another. Every answer from the phone port has the header `X-Taskboard-Mac: <mac id>`, and every push and
every `mac` object names its Mac. The app drops an answer that names another Mac than the one it asked.

The app saves `local_url` and `away_url` from every `mac` object that passes the address rules above. That's how a
paired phone learns the Tailscale address when it's turned on: over the connection it already has, with no second
pairing. A null `local_url` leaves the saved one alone. A null `away_url` means Tailscale was turned off, and removes
it.

## Signing

Every request except [pairing](#pairing) carries these headers:

| Header | Value |
|---|---|
| `X-Phone-Api` | The API version the request is written for: `1` |
| `X-Phone-Id` | The id the Mac gave this phone (`ph_…`) |
| `X-Phone-Time` | Now, in whole milliseconds since 1970 |
| `X-Phone-Nonce` | 16 random bytes, base64url (22 characters), new for every request |
| `X-Phone-Signature` | The request key's signature |
| `X-Phone-Face-Signature` | The Face ID key's signature, only on [requests that need it](#face-id) |

What's signed is eight lines joined by `\n`, with no newline at the end:

```text
taskboard-phone-v1
<mac id>
<phone id>
<method, upper case>
<request target: path and query exactly as sent, with /tasks/api and any percent-encoding>
<SHA-256 of the body's bytes, lower-case hex; of nothing when there's no body. For a file sent, `sha256` from the query>
<X-Phone-Time>
<X-Phone-Nonce>
```

The Face ID key signs the same lines with `taskboard-phone-face-v1` as the first one.

Signatures are ECDSA over P-256 with SHA-256, as the 64 bytes `r || s` (CryptoKit's `rawRepresentation`), base64url.
A high `s` is valid: CryptoKit doesn't normalise it, and the nonce already stops a copy. Public keys are the 65-byte
uncompressed point (`x963Representation`), base64url.

### The two keys

| Key | Kept as | Used for |
|---|---|---|
| Request key | Secure Enclave, `WhenUnlockedThisDeviceOnly` | Every request. It can't sign while the phone is locked, so a lock screen answer needs an unlock |
| Face ID key | Secure Enclave, `WhenUnlockedThisDeviceOnly`, with `.privateKeyUsage` and `.biometryCurrentSet` | The second signature. Changing the faces enrolled on the phone destroys it; the app then has to pair again |

A phone declares each key's type when it pairs: `secure_enclave`, or `software` in a debug build on a simulator. The
type is the phone's word, not a proof, so the Mac's confirm screen shows it. A released daemon refuses a
`software` key both when pairing and on every later request.

### How the daemon checks a request

In this order, stopping at the first that fails:

1. The route is on the list, else 404 `not_listed`. A listed path with another method is 405 `wrong_method`.
2. The source address isn't over the limit on bad attempts, else 429 `slow_down` (see below).
3. The body is at most 256 KiB, else 413 `too_big`. A [file](#sending-files) is at most 50 MiB.
4. The daemon speaks `X-Phone-Api`, else 426 `old_app` or `old_mac`.
5. Every header is there once and well formed, else 401 `unsigned`.
6. The phone is paired, else 401 `unpaired`. A removed phone and one never seen get the same answer.
7. Its keys' types are allowed, else 403 `software_key`.
8. The signature holds, else 401 `bad_signature`.
9. `X-Phone-Time` is within 60 seconds of the Mac's clock either way, else 401 `clock`, with the Mac's time in `now`.
10. This phone hasn't used the nonce before, on either way in, else 401 `replayed`. Used nonces are kept until their
    time leaves the window, and outlive a restart of the daemon.
11. The query and body have only the fields this file lists, else 400 `bad_request`.
12. A `request_id` this phone already used gets its first answer, or 409 `request_id_reused` ([Acting](#acting)).
13. The item in `for` is still waiting, else 409 `already_handled`. It belongs to the task or goal in the path, and its
    `can` lists this action, else 409 `conflict`. So answering a `lost` task, which would restart it, is refused: that
    takes `resume` and Face ID.
14. If the request needs Face ID, the second signature is there and holds, else 403 `needs_face_id`. One that's there
    but not needed must hold too.

A file being sent is checked by its headers and query before its body is read, so a phone that isn't paired sends
nothing. Once the whole body is in, it must hash to the query's `sha256`, else 400 `bad_request`.

A request that passes is the owner's, from the phone. The board's logs name the phone ("from Alex's iPhone"). The
origin is set inside the daemon: no header claims it, on this port or the main API.

On `clock`, the app keeps the difference for that Mac and sends the request once more with a new time and nonce. It
retries nothing else by itself.

**Bad attempts:** 20 refusals at steps 5 to 10 (or of a pairing request) within a minute from one source address stop
that address for 60 seconds, with `Retry-After`. The source is the connection's own address. Only on the listener behind
`tailscale serve` is it the `X-Forwarded-For` address that adds; anywhere else that header is ignored.

## Face ID

The daemon refuses these without the Face ID key's signature (403 `needs_face_id`):

| Action | Request |
|---|---|
| Run a goal, now or at a set time | `POST /goals/:id/run`, unless `at` is `"off"` |
| Resume a goal | `POST /goals/:id` with `paused: false` |
| Restart a goal's stopped tasks | `POST /goals/:id/restart` |
| Continue past a failed task, or let a held wave start | `POST /goals/:id/waves/:n/continue`, unless the wave is at a review stop and the goal isn't paused |
| Start a new task as it's made | `POST /tasks`, unless `status` is `"planned"` |
| Start a task, now or at a set time | `POST /tasks/:id/start`, unless `at` is `"off"` |
| Restart a task whose terminal closed | `POST /tasks/:id/resume` |
| Try a failed task again | `POST /tasks/:id/requeue` |
| Start a backlog item | `POST /backlog/:id/promote` |
| Run a goal as soon as it's planned | `POST /phone/goal-plans` and `POST /phone/goal-plans/:id/retry` with `run: true` |
| Cut a release, now or once work finishes | `POST /releases` |

Continuing a wave also resumes a paused goal, which is why a paused goal needs Face ID even at a review stop.

Something set for later asks once, when it's set. The Mac does it at its time with no phone involved. Everything else
never asks: answering, approving a design, continuing past a review stop, pausing, stopping, planning, saving, putting
off, dropping a start time and cancelling a cut that's waiting.

The daemon decides at the moment it acts. When a wave that was at a review stop has since failed, the request comes
back `needs_face_id`; the app asks for Face ID and sends it again, signed twice.

## Pairing

The owner scans a code with the phone, then confirms that phone on the Mac. The phone has to be on the Mac's network.

### The link

The code the Mac shows is this link, as a QR code. Builds that aren't a release also show it as text to copy, so a
simulator can take it without a camera.

```text
taskboard-pair://v1?mac=<mac id>&name=<Mac's name>&url=<local address>&cert=<fingerprint>&code=<code>
```

Values are percent-encoded. `url` is the Mac's address on the local network, never its Tailscale one. `cert` is the
[certificate's fingerprint](#the-certificate); it's there for every `https` address and left out for `http`. If `url`
doesn't connect, the app looks for the same `mac` and `cert` over Bonjour. `code` is 32 random bytes, base64url. It
works for 5 minutes and for one phone: the first request that presents it ties it to that request's two keys. A link
with another host than `v1` is from a newer Mac: the app says to update.

### Asking

The phone makes its two keys and sends one request:

```http
POST /tasks/api/phone/pair
{"code": "<code>", "name": "Alex's iPhone", "model": "iPhone18,1",
 "request_key": {"type": "secure_enclave", "public": "<base64url>"},
 "face_key": {"type": "secure_enclave", "public": "<base64url>"}}
```

It has every signing header, both signatures included, with `pair` as the phone id. The daemon checks them with the keys
in the body, which proves the phone holds both and that Face ID works. `name` is 1 to 60 characters.

The answer is an event stream that stays open until the owner decides, so the phone never asks twice. Comments keep it
alive every 20 seconds.

| Event | Data | Then |
|---|---|---|
| `waiting` | `{pairing, check, expires_at}` | Sent at once. The owner has 5 minutes |
| `paired` | `{phone: {id, name}, mac, alerts}` | The phone is paired. The stream ends |
| `refused` | `{code: "declined"\|"expired", error}` | The stream ends |

If the connection drops, the app may send the request again (new time and nonce) with the same code and keys until
`expires_at`. It gets `waiting` again, or `paired` if the owner confirmed meanwhile.

A code that's wrong, expired or tied to other keys is 403 `bad_code`. A software key on a released daemon is 403
`software_key`.

**The check number** is six digits that both screens show, so the owner confirms the phone in their hand. Each side
works it out: the first 4 bytes, as a big-endian number, of the SHA-256 of these four lines joined by `\n`, modulo
1,000,000, with leading zeros.

```text
taskboard-pair-check-v1
<code>
<request key's public, base64url>
<Face ID key's public, base64url>
```

The app compares its own number with `check` and stops if they differ.

### On the Mac

These are on the main API, not the phone port. The posts count only from the signed Mac app over `app.sock`
(`apporigin`), like its other clicks; anything else gets 403. So no agent or `tb` command can add a phone to a released
Mac app. A Windows release takes them only from the installed app, opened from the desktop, over its own `app.sock`; the
app isn't signed there, so that stops `tb` and plain requests but not a program written to get around it. A Linux release
takes them only from the app signed with Taskboard's own key that no agent started, with limits of the same kind (API.md,
"The app's own requests"). A development daemon takes the app's token instead, which an agent on that computer could
read, so there it's no protection.

| Request | Body | Answer |
|---|---|---|
| `GET /phones` | none | `{on, state: "healthy"\|"down"\|"off", why, url, away: {on, state, why, url}, phones: [{id, name, model, key_type, paired_at, last_seen}], pending: {pairing, name, model, key_type, check, expires_at}\|null}`. Never the code. `key_type` is `software` when either key is |
| `POST /phones` | `{on?: bool, away?: bool}` | As `GET /phones`. Turning `on` off turns `away` off too. `away: true` is 409 while phone access is off, or on a daemon that isn't a release |
| `POST /phones/pair` | `{}` | `{link, expires_at}`. A new link ends the one before. 409 while phone access is off or down |
| `POST /phones/pair/:pairing/confirm` | `{}` | As `GET /phones`. 409 once it expired |
| `POST /phones/pair/:pairing/decline` | `{}` | As `GET /phones` |
| `POST /phones/:id/remove` | `{}` | As `GET /phones` |

`state`, `why` and `url` are the local network's; `away` has Tailscale's. `why` is a sentence when it's down, such as
the macOS firewall blocking it, or Tailscale being signed out. It can also be set while it's healthy: phones connect, but
Bonjour was refused, so they may not find the Mac again after its address changes. `away.why` can be set
while it's off, too: nothing answers there any more, but Tailscale couldn't be asked to drop the address yet.

Removing a phone, on the Mac or with `POST /phone/leave`, ends its access at once on both ways in: its stream gets
`removed` and closes, its push token and keys are deleted, and its next request is 401 `unpaired`. Runs, starts and cuts
it already set stay set, and show on the Mac like any other.

## Requests

The rules every read and every action follows.

### Reading

Paged reads take `limit` (1 to 100, 30 by default) and answer `{items, total, next}`. `next` is null on the last page;
otherwise it goes back as `cursor`. A cursor is opaque. A page read later may repeat or miss an item that moved
meanwhile; the stream puts that right.

Long text is cut at 4,000 characters. Characters are Unicode scalar values, here and in every limit. An object with text
cut has `cut`, a list of the fields it happened to, and the rest comes from `GET /phone/text`.

`GET` answers have no `ok`. They're `Cache-Control: no-store`, but the app keeps its own copy of what it last showed,
for when a Mac can't be reached.

### Acting

Every `POST` body but a [file](#sending-files) is an object with `request_id`, a UUID the app makes for each tap. So after a timeout the owner can
press Retry without making two tasks. A retry sends the same id and body, signed afresh, Face ID included.

- The daemon saves the id before the action starts, and keeps it for 24 hours and through a restart.
- A repeat gets the first one's answer and does nothing. If the first is still running, the repeat waits for it.
- An action that fails frees its id, so a retry does it.
- A repeat of one that a restart of the daemon cut short is 409 `conflict`, once: the daemon can't tell how far it got,
  and `error` says to check first. That frees the id too.
- The same id with another path or body is 409 `request_id_reused`.

Text over its limit is 400 `bad_request`, never cut: 4,000 characters for an answer (each of `other`'s too), 2,000 for a `note` or a release's
`notes`, 1,000 for a `focus`, 300 for a `title` (200 for an idea's) or a `reason`, 80 for a release's `name`, and 20,000
for an idea's `detail`. Editing a planned task takes 20,000 for `detail` and 4,000 for `done_when`.

Actions on something that needs the owner also take `for`, the `key` of the [needs item](#needs_item) being answered. If
that item was already handled, or the task now asks something else, the answer is 409 `already_handled` and nothing
happens. `for` is required where the table says so.

The answer to an action is `{"ok": true}` plus the fields listed. It's never the whole task or goal, even where the
reused route answers one on the main API. What changed arrives on the stream. No sentence a phone gets, errors included,
names a `tb` command: the phone port rewords those.

`at` is a minute in the Mac's own time zone, `YYYY-MM-DDTHH:MM`. `mac.tz` has the zone. The app shows it as a 12-hour
time.

## Reads

None of these needs Face ID.

### New routes

| Request | Query | Answer |
|---|---|---|
| `GET /phone/mac` | none | [`mac`](#mac) |
| `GET /phone/me` | none | `{phone: {id, name, key_type, paired_at}, alerts, push: {state: "on"\|"no_token"\|"refused"\|"off", why}}`. `off`: this Mac has no push key set up |
| `GET /phone/projects` | paged | Items `{name, can_run, releases}`. `can_run`: it has a checkout on this Mac. `releases`: they're on for it |
| `GET /phone/needs` | `project`, `later=1`; paged | [`needs_item`](#needs_item)s, most urgent first. `later=1` lists what's put off instead, soonest back first |
| `GET /phone/needs/held` | `project`; paged | [`needs_item`](#needs_item)s the owner answered for when work hours open, next to go first. `held` has the answer. They aren't in `/phone/needs` until it's taken back. Read it again on the `held` event |
| `GET /phone/needs/closed` | `project`; paged | Closed today: `{ref, title, project, goal: {ref, name}\|null, how: "not_needed"\|"cant_do", at}`, last closed first. The owner's to-dos they closed since midnight on the Mac without doing them. It changes only with `needs` and `needs_gone` |
| `GET /phone/goals` | `state=running\|ready\|finished` (required), `project`; paged | [`goal_row`](#goal_row)s, last changed first |
| `GET /phone/goals/:id` | none | [`goal`](#goal) |
| `GET /phone/goal-plans` | paged | [`goal_plan`](#goal_plan)s that aren't planned yet, and those with a `row`, newest first |
| `GET /phone/goal-plans/:id` | none | A `goal_plan`, also after it became a goal or a task |
| `GET /phone/tasks` | `goal=<G3>\|none`, `state=running\|needs\|queued\|planned\|done`, `project`; with a goal also `group`, `q`, `wave`; paged | [`task_row`](#task_row)s. With a goal, in the goal's order; else last changed first. [Finding a goal's tasks](#finding-a-goals-tasks) says what the last three do |
| `GET /phone/tasks/:id` | none | [`task`](#task) |
| `GET /phone/history` | `of=<T12\|B7>`; paged | `{id, at, who, text}`, newest first. No terminal output, paths or handoff |
| `GET /phone/attachments` | `of=<T12\|G3\|I4\|B7\|plan:7>`; paged | [`attachment`](#attachment)s, newest first. A goal's include its tasks' |
| `GET /phone/text` | `of`, `field`, `from` | `{text, next}`, for a [field that was cut](#text-that-was-cut): 20,000 characters from character `from` (0 by default). `next` is where the rest starts, or null |
| `GET /phone/ideas` | `project`, `state`; paged | [`idea_row`](#idea_row)s, ones with an open question first, then last changed. Shelved and dropped ones only by `state` |
| `GET /phone/ideas/:ref` | none | [`idea`](#idea) |
| `GET /phone/backlog` | `project`, `kind`; paged | [`issue_row`](#issue_row)s that are open, newest first |
| `GET /phone/backlog/:id` | none | [`issue`](#issue) |
| `GET /phone/releases/:ref` | `project` (with `unreleased`) | [`release`](#release). `:ref` is `R9` or `unreleased` |
| `GET /phone/releases/:ref/work` | `project` (with `unreleased`); paged | `{ref, title, goal, pr}` for each task in it |
| `GET /phone/events` | none | The [event stream](#event-stream) |

### Text that was cut

`GET /phone/text` takes these, and they're the only fields `cut` can name:

| Thing | `of` | `field` |
|---|---|---|
| Task | `T12`, `H4` | `detail`, `done_when`, `result` |
| Goal | `G3` | `outcome`, `result` |
| Goal plan | `plan:7` | `words` |
| Needs item | its `key` | `text`, `background`, `changes` |
| Idea | `I4` | `detail` |
| Backlog item | `B7` | `detail`, `said`, `how` |
| Release | `R9` | `notes` |

Another `field` is 400 `bad_request`. A needs item that was handled is 404 `not_found`.

### Reused routes

As in API.md, with the query limited to what's here. `limit` follows the rule above, 30 by default and 100 at most.

| Request | Query | For |
|---|---|---|
| `GET /handled` | `project`, `limit`, `before` | Questions the board answered itself |
| `GET /releases` | `project`, `limit`, `before` | How much is unreleased, the waiting or running cut, and releases |
| `GET /search` | `q`, `kind`, `project`, `open`, `limit` | Finding a goal, task, backlog item or idea by name. Marks in words make no difference: `wifi`, `wi-fi` and `app's` find Wi-Fi and app’s. `kind` is `goal`, `task`, `issue` or `idea`. A task's `state` is its `status`, or `failed` |
| `GET /tasks/files/:id` | none | An attached file. Over 50 MiB is 413 `too_big` |

## Actions

"Face" is [Face ID](#face-id): yes, no, or it depends. "For" says the body must have `for`. Bodies leave out
`request_id`, which all of them take.

### Needs me

| Request | Body | Face | For | Answers |
|---|---|---|---|---|
| `POST /tasks/:id/answer` | `{text, when: "now"\|"morning", files?: [id], keep?: [attachment id]}` | no | yes | `held_until`: when the Mac sends it (local minute), or null if it went now. `files`: `[{id, name}]`, the attachments that [go with it](#files-with-a-reply). `morning` waits for work hours to open. An answer that already waits is replaced |
| `POST /tasks/:id/pick` | `{answers: [[option index]], other?: [str\|null], when?: "now"\|"morning", files?: [id], keep?: [attachment id]}` | no | yes | `held_until` and `files`, as above. `answers` has one list per question, indexes from 0, and `other` the owner's own words per question. A question that takes one choice takes one option or words, not both. Can take 60 seconds; the app waits 75 |
| `POST /tasks/:id/take-back` | `{}` | no | yes | none. The answer that waits for work hours is dropped with its files, and the question is in `/phone/needs` again |
| `POST /tasks/:id/design/approve` | `{}` | no | yes | none |
| `POST /tasks/:id/design/changes` | `{note, files?: [id]}` | no | yes | none |
| `POST /tasks/:id/did` | `{note?, files?: [id]}` | no | yes | none |
| `POST /tasks/:id/owner-answer` | `{answer: "not_needed"\|"cant_do"\|"waiting", note?, until?, files?: [id]}` | no | yes | `waiting` needs `until`, a day to come (`YYYY-MM-DD`); `note` says who it waits on |
| `POST /tasks/:id/owner-reopen` | `{}` | no | no | Undoes `not_needed`, `cant_do` or Done on a to-do: it waits on the owner again, as an item with a new key. 409 when it isn't done |
| `POST /goals/:id/waves/:n/continue` | `{}` | depends | yes | none |
| `POST /alerts/:id/snooze` | `{mins}`, `{until: "tomorrow"\|"back"}` or `{after_goal: "G3"}` | no | no | `:id` is the item's `put_off_id`, percent-encoded. `back`: until the owner is back after their next stretch away |
| `POST /alerts/:id/dismiss` | `{}` | no | no | none. Only when the item's `can` has `dismiss`, else 409. `restore` takes it back |
| `POST /backlog/:id/critical` | `{approve: bool}` | no | no | none. `:id` is the item's `issue`. Approved, its fix runs before the PR merges; rejected, it goes back to the backlog and stops holding the PR. 409 once it's answered |
| `POST /alerts/:id/restore` | `{}` | no | no | Brings a put-off item back now |
| `POST /handled/:id/pull-back` | `{}` | no | no | `said` |

On the phone port `snooze` and `restore` do more than on the main API. Both take the `put_off_id` of every needs item,
a `failed` or `plan` one included, and `restore` ends a put-off as well as a dismissal.

### Sending files

Pictures and files go with a new task, goal plan, idea or backlog item. Each is sent first, by itself, and the request
that makes the item then names them all in `files`. So nothing starts before every file has arrived, and an item whose
request fails has taken none of them. The files become the item's [attachments](#attachment), and the agent that plans
or does the work is told about them and can open them.

| Request | Body | Face | Answers |
|---|---|---|---|
| `POST /phone/files` | The file's bytes | no | `file`: `{id, name, bytes}`. Its query has `request_id`, `name` and `sha256`, the body's SHA-256 in lower-case hex |
| `POST /phone/files/:id/drop` | `{}` | no | none. Removes a file nothing has named, when the owner takes it off again. 409 once something has it |

- A file is at most 50 MiB, else 413 `too_big`. An item takes up to 10, else 400.
- A send that stops leaves nothing behind. Sent again with the same `request_id`, it starts over, or gets the first
  one's answer when that had arrived.
- A send that moves nothing for a while is cut off. One that keeps moving may take as long as it needs.
- A file nothing names is removed after an hour. Naming one that's gone, or that another item took, is 409 `conflict`,
  and the item isn't made.
- `name` keeps its last part only, without folders. The app sends a HEIC picture as JPEG: Claude can't open HEIC.
- Only when `mac.features` has `files`.

#### Files with a reply

An answer, a picker's choices, a design's changes and a to-do's reply take `files` too, when `mac.features` has
`reply_files`. They become the task's attachments, and the agent that gets the reply is told where they are. A to-do's
files also reach the tasks that wait for it. When a file can't go, the reply doesn't either.

An answer that waits for work hours has its files in `held.files`, by attachment id. Taking the answer back, or
replacing it, takes them off the task. To send some of them again, name them in `keep`:

- Sending it now: the same answer with `when: "now"`, and all of them in `keep`.
- Changing it: take it back, then send the new answer with the ones to have in `keep` and any new ones in `files`.
- Without `keep`, an answer that says the same as the one that waits has all its files. Any other has none of them.
- `keep` takes only files that a reply to the same task brought, else 400. Ones taken off over a day ago may be gone
  from the Mac: 409 `conflict`.

### Goals and tasks

| Request | Body | Face | Answers |
|---|---|---|---|
| `POST /goals/:id/run` | `{now?, at?, past_limit?}` | depends | `limit_hint`: a line to show when the usage limit will hold it, or null. Sending it again with `past_limit: true` runs it anyway. `now: true` runs it outside work hours too. `at: "off"` drops the start time |
| `POST /goals/:id` | `{paused: bool}` | depends | none |
| `POST /goals/:id/restart` | `{}` | yes | `restarted_now`: how many tasks |
| `POST /tasks/stop` | `{refs: ["T4"\|"G3"]}` | no | `tasks`: the refs being stopped. `paused`: the goals paused. A goal's ref stops all its tasks and pauses it. A working one can stay open: [`stop`](#a-stop-that-hasnt-happened) |
| `POST /tasks` | `{title, detail?, project, goal_id?, status: "planned"}` to save, or `{title, detail?, project, goal_id?, pickup: {mode: "new"}}` to start; `not_backlog?`, `files?: [id]` | depends | `ref` |
| `POST /tasks/:id/start` | `{mode: "new", at?, past_limit?}` | depends | `limit_hint`, as for a goal |
| `POST /tasks/:id/resume` | `{mode: "fresh"\|"reopen"}` | yes | none |
| `POST /tasks/:id/requeue` | `{}` | yes | none |
| `POST /phone/tasks/:id/edit` | `{title?, detail?, done_when?, project?, files?: [id], remove?: [attachment id]}` | no | `ref`. What's left out stays as it is. `files` are added, and `remove` takes attachments off. Only when its `can` has `edit`: an agent's task that's `planned`, else 409 |
| `POST /phone/tasks/:id/drop` | `{}` | no | none. Deletes a planned task. Only when its `can` has `drop`: one that's in no goal, else 409 |
| `POST /phone/goal-plans` | `{words, project, run: bool, as?: "task"\|"goal"\|"auto", files?: [id], copy?: [attachment id]}` | depends | `plan`: the [`goal_plan`](#goal_plan). `words` is 1 to 20,000 characters. `as` is what to make of them, a goal when it's left out; with `auto` Claude picks. `copy` takes files a phone sent with something else, to plan changed words again |
| `POST /phone/goal-plans/:id/plan-as` | `{as: "task"\|"goal"}` | no | `plan`: a new one of the same words and files, planned as the [other kind](#planned-both-ways). 409 unless the first is planned as the one kind, work on it hasn't begun and it has no other yet |
| `POST /phone/goal-plans/:id/retry` | `{words?, run: bool}` | depends | `plan`. Only a failed one, else 409 |
| `POST /phone/goal-plans/:id/drop` | `{}` | no | Stops it if it's being planned, and takes it off the list. 409 once it's planned |
| `POST /phone/goals/:id/drop` | `{}` | no | `words`, `project`: what it was planned from, to plan it again. The goal is archived, and the idea it came from is open again. Only when its `can` has `drop`: a goal that's `ready` and isn't set to run later, else 409 |
| `POST /phone/goals/:id/restore` | `{}` | no | Takes that back. 409 when it wasn't dropped |
| `POST /phone/goals/:id/replan` | `{}` | no | `plan`: a new [`goal_plan`](#goal_plan) from the same words, which Claude writes knowing what the check found. The goal is dropped, as above, and an idea it came from goes to the new goal. The new one doesn't run by itself. Only when its `can` has `replan`: a goal that can be dropped and whose plan check found problems, else 409 |

A new task whose title matches open backlog work is 409 `backlog_match`, with `matches: [{ref, title}]`. The app shows
them; the owner starts one of those instead, or sends the task again with `not_backlog: true`.

### Ideas, backlog and releases

| Request | Body | Face | Answers |
|---|---|---|---|
| `POST /ideas` | `{title, detail?, project, files?: [id]}` | no | `ref`. To research it first, follow with `dig` |
| `POST /ideas/:ref/answer` | `{round, question, answer}` | no | none |
| `POST /ideas/:ref/dig` | `{focus?, web?}` | no | none |
| `POST /ideas/:ref/stop` | `{}` | no | none. Stops the research: the idea is `reported` again when it has a report, else `new`, with no `error`. 409 when nobody is researching it. Only when `mac.features` has `stop_research` |
| `POST /ideas/:ref/plan` | `{}` | no | none |
| `POST /ideas/:ref/shelve` | `{}` | no | none |
| `POST /ideas/:ref/drop` | `{}` | no | none |
| `POST /backlog` | `{title, kind, project, detail?, files?: [id]}` | no | `ref` |
| `POST /backlog/:id/promote` | `{where: "board"}` | yes | `ref`, `status: "queued"\|"planned"`. `planned` when its goal isn't running: the task then needs a start of its own |
| `POST /backlog/:id/drop` | `{reason?}` | no | none |
| `POST /backlog/:id/reopen` | `{}` | no | none. Puts a dropped item back in the open ones. Only when `mac.features` has `reopen` |
| `POST /releases` | `{name, project, notes?}` with `now: true` or `after: ["T4"\|"G3"]` (1 to 20) | yes | Exactly one of `now` and `after`, else 400. The board cuts it in the background |
| `POST /releases/pending/cancel` | `{project}` | no | none |

### This Mac and this phone

| Request | Body | Face | Answers |
|---|---|---|---|
| `POST /hours` | `{today_until: "HH:MM"\|"off"}` | no | `hours`, as in `mac`. No other setting changes from a phone |
| `POST /phone/push` | `{token, environment: "sandbox"\|"production"}` | no | `push`, as in `GET /phone/me`. Sent at each launch when either changed. `token` is Apple's, in hex |
| `POST /phone/alerts` | Any of `{question, approve, broken, idle, finished}`, each a bool | no | `alerts`: all five |
| `POST /phone/leave` | `{}` | no | Disconnects this phone |

## Event stream

`GET /phone/events` answers `text/event-stream`. The app keeps one open per Mac while it's in the foreground and closes
it in the background. A second one from the same phone closes the first. The signature is checked once, on opening.

```text
id: 7c1e-1042
event: task
data: {"task":{"ref":"T12",…}}

```

- **Ids** are opaque strings, in order, and given only to events that change something. `hello`, `reset` and `removed`
  have none.
- **Data** is one line of JSON.
- **Keepalive:** `: keepalive` after 20 seconds with nothing sent. The app takes 45 silent seconds as a lost connection.
- **Replay:** on reconnecting, the app sends `Last-Event-ID`. The daemon sends every event since, in order, after
  `hello`. It keeps at least the last 10 minutes of events, or the last 2,000 if that's fewer.
- **Reset:** when it no longer has that id (too old, or from before a restart), it sends `reset` after `hello`. The app
  re-reads what's on screen and drops the rest of its saved copy when next opened.
- **Slow readers:** the daemon never waits for a phone. One that falls 256 events behind is disconnected, and catches up
  by reconnecting.
- **Reconnecting:** after 1, 2, 4, 8, 16 and then every 30 seconds, and at once when the phone's network changes or the
  app is opened. Each try takes [both ways in](#which-way-the-app-uses). This is the only thing the app does on a timer.

`Last-Event-ID` isn't signed: it only chooses where a stream the phone may already read starts.

| Event | Data | When |
|---|---|---|
| `hello` | `{mac}` | First on every connection |
| `reset` | `{}` | The gap can't be replayed |
| `mac` | `{mac}` | Its counts, hours, usage, name or addresses changed. At most once a minute for usage alone |
| `needs` | `{item}` | An item appeared, changed, was put off or came back |
| `needs_gone` | `{key, how, at}` | It was handled. `how` is a sentence ("Answered on the Mac."). `at` is when, or null when the Mac can't tell |
| `held` | `{}` | The answers that wait for work hours changed |
| `goal` / `goal_gone` | `{goal: goal_row}` / `{ref}` | Changed / archived or deleted |
| `goal_plan` / `goal_plan_gone` | `{plan}` / `{id}` | Changed / dropped |
| `task` / `task_gone` | `{task: task_row}` / `{ref}` | Changed / deleted |
| `idea` / `idea_gone` | `{idea: idea_row}` / `{ref}` | Changed / deleted |
| `issue` / `issue_gone` | `{issue: issue_row}` / `{ref}` | Changed / no longer open |
| `releases` | `{project}` | A release, cut or build of that project changed |
| `handled` | `{project}` | Handled for you changed |
| `removed` | `{}` | This phone was removed. The stream ends |

An event has the whole row as it is now, so applying one twice does no harm. Several changes to one thing within 250 ms
come as one event. The app opens the stream before it reads a list, and applies what arrives after. When an event names
the thing whose page is open, or `releases` or `handled` names the project on screen, the app reads that page again, at
most once a second.

## Shapes

Readers skip fields and values they don't know. A field that may be null says so.

### `mac`

The Mac itself, for its card and for `hello`.

```jsonc
{"id": "mac_…", "name": str, "version": str,               // the daemon's version
 "local_url": str|null,                                    // null while the Mac is on no network
 "away_url": str|null,                                     // its Tailscale address while that's on, even when it's down
 "api": int, "min_api": int, "features": [str],            // see Versions
 "tz": str,                                                // "America/Denver"
 "running": {"goals": int, "tasks": int}, "needs": int,    // needs: without what's put off
 "hours": {"on": bool, "open": bool, "span": str, "today_until": "HH:MM"|null, "next_open": local minute|null},   // span: "9:00 AM to 5:00 PM, weekdays"
 "usage": [{"key", "label", "pct", "resets_at"}]}
```

`hours` and `usage` have the meanings of `GET /hours` and `GET /usage` in API.md.

### `needs_item`

One thing that waits for the owner.

```jsonc
{"key": "k_…",                // this one ask, unique across Macs, 1 to 64 ASCII characters
 "kind": "question"|"design"|"todo"|"stage"|"failed"|"lost"|"plan"|"alert",
 "at": iso, "urgent": bool, "project": str|null,
 "ref": "T12"|"H4"|"G3"|null, "goal": {"ref", "name"}|null, "wave": int|null,
 "plan": int|null,            // alert: the goal plan that couldn't be planned
 "release": str|null,         // alert: the release of `project` whose cut was dropped, to cut again with POST /releases
 "issue": "B7"|null,          // alert: the backlog item that holds a PR until the owner approves or rejects its fix
 "title": str,                // the task's or goal's name
 "text": str,                 // the question, or what's needed
 "background": str|null,      // what the work is and why it asks
 "gist": [str],               // what a long background comes down to, up to 5 points. Empty for a short one, and until the Mac has it
 "holds": int,                // how many tasks can't go on until it's settled
 "changes": str|null,         // design: what it changes
 "steps": [str],              // todo: its steps, when it's written as a list. background is then what came before them
 "finished": [str], "next": [str],   // stage: the tasks that finished, and the ones that start when it continues, up to 50
 "waiting": [str],            // failed: the tasks that can't go on until it's settled, up to 50
 "ask": ask|null,             // API.md's ask: {picker, questions: [{question, header, multi, options: [{label, description}]}]}
 "can": [str], "face_id": [str],
 "put_off_id": str|null,      // for /alerts/:id/snooze
 "later": {"until": iso|null, "after_goal": "G3"|null, "back": bool}|null,   // back: until the owner is back
 "held": {"said": str, "until": local minute, "answers": [[int]]|null, "other": [str|null]|null, "files": [{"id": int, "name": str}]}|null,   // in /phone/needs/held: the owner's answer, for a picker what they chose and wrote, and its files
 "cut": [str]}
```

`key` stays the same while the same thing waits, through a put-off and a restart of the daemon. A new question on the
same task gets a new key. `kind: "plan"` is a goal Claude planned, from words or an idea, that's ready to review.
`alert` is anything else the board raised, such as a broken main branch.

`stage` is a goal that won't go past `wave` until the owner continues it: the wave is at a review stop, it finished with
a failed task, or it's held. `text` says which, and `ref` is the goal. A failed task also has a `failed` item of its
own, whose `ref` is the task: `try_again` there runs the task again, and `continue` on the `stage` goes on without it.

`can` lists what the app may offer, and `face_id` which of those need Face ID now:

| `can` | Request |
|---|---|
| `answer`, `answer_later` | `/tasks/:id/answer` with `now`, `morning`. A choice in an ask with `picker: false` is sent as its label |
| `pick`, `pick_words`, `pick_later` | `/tasks/:id/pick`: an ask with `picker: true`. With `other`, and with `morning`, only when `can` has the second and third |
| `take_back` | `/tasks/:id/take-back`: an answer that waits for work hours |
| `approve`, `changes` | `/tasks/:id/design/…` |
| `done`, `not_needed`, `cant_do`, `waiting` | `/tasks/:id/did`, `/tasks/:id/owner-answer` |
| `continue` | `/goals/:id/waves/:n/continue` with `wave` |
| `resume`, `try_again` | `/tasks/:id/resume`, `/tasks/:id/requeue` |
| `run` | `/goals/:id/run` |
| `dismiss` | `/alerts/:id/dismiss` with `put_off_id` |
| `approve_fix`, `reject_fix` | `/backlog/:id/critical` with `issue`, and `approve` true or false |
| `put_off`, `bring_back` | `/alerts/:id/snooze`, `/alerts/:id/restore` |

### `goal_row`

A goal in a list.

```jsonc
{"ref": "G3", "name": str, "project": str, "tldr": str,    // tldr up to 200 characters
 "state": "running"|"ready"|"finished",
 "paused": bool, "start_at": local minute|null,
 "total": int, "done": int, "active": int, "queued": int, "needs": int, "failed": int,
 "counts": {"needs": int, "stuck": int, "working": int, "waiting": int, "done": int},   // its tasks by group; they add up to total
 "now": [{"ref", "title", "status"}],                      // running now, 3 at most
 "stuck": str|null,                                        // why nothing moves, in a sentence
 "stop": {"asking": bool, "words": str}|null,              // a stop that hasn't happened, below
 "finished_at": iso|null, "updated_at": iso}
```

`ready` is a goal with nothing started or queued. `running` is one that was started and isn't finished, paused or not.

### `goal`

`goal_row` plus:

```jsonc
{"outcome": str, "result": str|null,        // result: what a finished goal did
 "waves": [{"wave", "name", "state", "total", "done", "failed", "stop_after", "counts"}],   // API.md's states; 100 at most
 "plan_check": {"state": "running"|"done"|"failed"|"skipped", "problems": [str]}|null,   // 20 problems at most
 "attachments": int, "needs_key": str|null,
 "plan": made_from|null,                    // what it was planned from, below
 "can": [str], "face_id": [str], "cut": [str]}
```

`made_from` is `{"id": int, "words": str, "other": other|null, "cut": [str]}`: the [goal plan](#goal_plan) it came from,
the owner's words, and their plan [as the other kind](#planned-both-ways). It's null when it wasn't planned from words.

Its tasks come from `GET /phone/tasks?goal=`. `can` here also has `run_at`, `unschedule`, `pause`, `unpause`,
`restart`, `stop`, `drop` and `replan`.

### `goal_plan`

Work described in words, which Claude plans on the Mac into a goal or one task.

```jsonc
{"id": int, "words": str, "project": str, "created_at": iso,
 "state": "planning"|"failed"|"planned",
 "step": str|null,               // what it's doing now, in a few words
 "error": str|null,              // why it failed
 "as": "goal"|"task"|"auto",     // what was asked for. With auto, Claude picks
 "goal": "G3"|null,              // once planned into a goal
 "task": "T12"|null,             // once planned into a task
 "row": task_row|null,           // that task, until it's done or put in a goal
 "attachments": int,
 "other": other|null,            // the same words planned as the other kind, below
 "run": bool,                    // it runs as soon as it's planned
 "run_dropped": str|null,        // why it didn't after all
 "cut": [str]}
```

A task it makes is `planned`, with a title, details, when it's done and an estimate. It waits for the owner to start it,
and they can edit it first.

With `run`, a goal runs once the plan check passes, and a task as soon as it's planned. If planning fails or the check finds a problem, `run` turns false,
`run_dropped` says why and the owner is told with a [`broken` push](#push-notifications). Planning that a restart of the
daemon cut short is `failed`, never lost.

#### Planned both ways

The same words can be planned as a task and as a goal. `other` names the second plan on the first and the first on the
second: `{"id": int, "as": "goal"|"task"|"auto", "state": "planning"|"failed"|"planned", "ref": "T12"|"G3"|null}`. Both
stay until work on one begins. The Mac then drops the other: a task is deleted, a goal archived. Dropping the second
while it's being planned leaves the first as it was. The stream tells of the second with its own `goal_plan` event.

### `task_row`

A task in a list.

```jsonc
{"ref": "T12", "title": str, "project": str, "goal": {"ref", "name"}|null, "wave": int|null,
 "kind": "agent"|"design"|"research"|"brainstorm"|"human",
 "status": "planned"|"queued"|"working"|"needs"|"done", "failed": bool, "lost": bool, "starting": bool,
 "stopped": bool,                // the owner closed its terminal; it waits for `resume` or `start`
 "stop": {"asking": bool, "words": str}|null,   // a stop that hasn't happened, below
 "group": "needs"|"stuck"|"working"|"waiting"|"done",   // which of its goal's groups it's in, below
 "latest": str|null,             // up to 240 characters
 "waiting": str|null,            // why it isn't starting
 "start_at": local minute|null,
 "pr": {"num", "checks", "review"}|null,
 "updated_at": iso}
```

`checks` is `"pass"|"fail"|"pending"|"none"|null` and `review` is `"approved"|"changes"|"pending"|"none"|null`, null
until the board has looked.

`state` in `GET /phone/tasks` is `status`, with `running` for `working` and for a queued task that's starting.

#### A stop that hasn't happened

`POST /tasks/stop` answers before the terminals close. Midna asks the owner on the Mac before it kills a working agent,
unless its `agents.may_force_close` is on, and the agent works on until they answer. `stop` says so with `asking: true`.
It turns null once the terminal closes: they approve it, or the agent ends its turn first. When the terminal stays open
(they say no, a rule keeps it open, Midna restarts or doesn't answer), `asking` is false and `words` says why, for an
hour or until the next stop. A goal's `stop` speaks for all its tasks. Show `words` as they are.

#### Finding a goal's tasks

Each task is in one group, by what it means to the owner:

| `group` | The task |
|---|---|
| `needs` | Waits for the owner: an answer, a look at its design, or a step only they can do |
| `stuck` | Failed, lost its terminal, or was stopped |
| `working` | Works, or is starting. Also one that waits for something but goes on by itself |
| `waiting` | Is planned, queued, set for a time, or held |
| `done` | Is done, or was left undone on the owner's word |

`counts` in `goal_row` and in each wave says how many tasks each group has, so the `goal` event brings new counts.
`GET /phone/tasks` with a `goal` takes three more parameters. A task has to match all that are given, and `total` is how
many do. Without a `goal` they are a 400.

- `group`: one group or more, with commas between them.
- `wave`: a wave's number.
- `q`: words to find in the title and ref. Each word has to start a word there, or, from three letters on, be inside
  one. Capitals, apostrophes and hyphens make no difference, and words with no letter or number find nothing. Tasks where
  every word starts one come first, then by group in the order above, then in the goal's order.

### `task`

`task_row` plus:

```jsonc
{"detail": str, "done_when": str|null,      // done_when: only while it's planned. After that it's the end of detail
 "est_min": int|null,                       // the estimate, in minutes of an agent's work
 "plan": made_from|null,                    // what it was planned from, as in `goal`
 "result": str|null, "started_at": iso|null, "finished_at": iso|null,
 "pr": {"num", "url", "title", "checks", "review", "label", "failing": [str]}|null,   // failing: 10 names at most
 "attachments": int, "needs_key": str|null, "can": [str], "face_id": [str], "cut": [str]}
```

`can` here also has `start`, `start_at`, `unschedule`, `stop`, `edit` and `drop`. When `needs_key` is set, `GET /phone/needs` has that
item, and `for` takes the key.

A `lost` task always has `resume`. When the owner closed its terminal by hand, `GET /phone/needs` usually leaves it out:
`needs_key` is null, and `resume` is sent without `for`.

### `attachment`

`{"id": int, "kind", "title", "at", "ref": "T12"|"G3"|"I4"|"B7"|null, "url": str|null, "file": str|null}`. `url` is a web page. `file`
is a path on the phone port (`/tasks/files/12`), fetched with a signed request. Never a path on the Mac's disk. `ref`
is null for a goal plan's.

### `idea_row`

`{"ref": "I4", "title", "project", "state", "planning": bool, "questions": int, "goal": "G3"|null, "updated_at",
"researching_since": iso|null}`. `researching_since` is when the research that's going on began, and null when there's
none. Macs from before it was added leave it out.

### `idea`

`idea_row` plus `{"detail": str, "report": round|null, "error": str|null, "attachments": int, "cut": [str]}`. `report` is API.md's idea
round for the latest report. It's sent whole: it's written once and doesn't grow. The app skips block types it doesn't
know.

### `issue_row`

`{"ref": "B7", "kind": "bug"|"gap"|"follow"|"clean", "title", "project", "goal": {"ref", "name"}|null, "created_at"}`.

### `issue`

`issue_row` plus `{"state", "detail": str|null, "said": str|null, "how": str|null, "attachments": int, "cut": [str]}`.

### `release`

What a release page shows:

```jsonc
{"ref": "R9"|"unreleased", "project": str, "name": str, "notes": str|null, "tasks": int,
 "state": "unreleased"|"building"|"out"|"failed"|"unknown",     // unknown: the board can't see its build
 "cut_at": iso|null, "failed_at": iso|null, "failed_reason": str|null,
 "run_url": str|null, "page_url": str|null, "cut": [str]}
```

A cut that's waiting or whose script is running isn't a release yet. It's `pending` in `GET /releases`, with its last 20
lines of output, and `dropped` there says why one didn't happen.

## Push notifications

The Mac sends them through Apple (APNs) to each paired phone with a token, for the kinds that phone has on. All five
kinds are on when a phone pairs. The text passes through Apple's servers; it never has code, file paths or background.

Headers: `apns-topic` is `com.mrgnhnt.taskboard.ios`, `apns-push-type: alert`, `apns-priority: 10`, `apns-collapse-id`
the key, so a changed item replaces its own notification.

```json
{"aps": {"alert": {"title": "Question", "subtitle": "webapp",
                   "body": "Which page should it link from?\n1. Cart\n2. Account"},
         "category": "tb.question.2", "thread-id": "mac_5dQ0hZ7rTqWc.G3", "sound": "default", "mutable-content": 1},
 "tb": {"v": 1, "mac": "mac_5dQ0hZ7rTqWc", "kind": "question", "what": "question",
        "key": "k_Vb81nXw2RkCq", "ref": "T12", "goal": "G3", "project": "webapp",
        "ask": {"picker": false, "options": ["Cart", "Account"]}}}
```

`thread-id` is the Mac id and the goal, else the task, else nothing. A payload is at most 4,096 bytes: the daemon
shortens `body`'s text until it fits, never the project or the options.

`title` says what kind it is, such as "Question", "Terminal closed" or "Goal finished". `subtitle` is the project, and so
is `tb.project`; without one there's no `subtitle` and `project` is null, as for `idle`. `body` is the question or what
happened, then the numbered options.

`mutable-content` is on every alert, so iOS runs the app's notification service extension before showing it. One the
extension doesn't change shows as it was sent.

| `kind` | `what` | Sent for | Category |
|---|---|---|---|
| `question` | `question` | An agent asks something. Not a Claude permission prompt, which only shows on Needs you | See below |
| `approve` | `design`, `todo`, `stage`, `plan` | A design to approve, a to-do, a goal at a review stop, a new plan ready | `tb.approve` |
| `broken` | `task`, `terminal`, `release`, `plan`, `urgent` | A failed task, a closed terminal, a failed release, planning that failed, an urgent problem such as a broken main | `tb.broken` |
| `idle` | `idle` | Work is ready but nothing has run for 10 minutes in work hours. Once, until something runs | `tb.idle` |
| `finished` | `goal` | A goal finished: its name and result. No sound | `tb.finished` |

A tap opens the thing named by `mac` and `ref`: its needs item, goal or release. `idle` opens that Mac's goals that are
ready.

`what: "plan"` also has `plan`, the [goal plan](#goal_plan)'s id. There are four:

| Push | `ref` | `key` | A tap opens |
|---|---|---|---|
| `approve`: planned, ready to review | the goal | its needs item's | the goal |
| `approve`: planned into one task, ready to start | the task | its own | the task |
| `broken`: planned, but it didn't run as asked (`run_dropped`). Sent instead of the `approve` one | the goal, or the task | its needs item's, or the task's own | the goal or task |
| `broken`: planning failed | null | its own | the goal plan |

`plan` is null for a goal planned from an idea.

### Answering from the notification

| Category | When | Buttons |
|---|---|---|
| `tb.question` | No options | Reply |
| `tb.question.1`, `.2`, `.3` | One question, that many options, `picker: false` | One per option, and Reply |
| `tb.pick.1`, `.2`, `.3` | The same with `picker: true` | One per option |
| `tb.question.open` | More than three options, several questions, or one that takes several choices | None: a tap opens it in the app |

Actions are `tb.option.0` to `tb.option.2` and the text action `tb.reply`, all with `.authenticationRequired`.

Apple fixes a category's button titles when the app registers it, so in these categories they read "1", "2", "3" and
`body` numbers the options. The extension registers a category for that one question, named after the one sent, the Mac
and the key, with the labels as its titles, and takes the numbered options off `body`. They stay when a label has more
than 32 characters, since a button may cut it. If the extension doesn't finish in time, the notification shows as it was
sent. `xcrun simctl push` never runs the extension, so only a push sent through Apple shows these buttons on a simulator.

A button or reply sends `/tasks/:id/answer` with `when: "now"` and the option's label or the text, or `/tasks/:id/pick`
for `tb.pick.*`. Both have the payload's `key` as `for`. If the request fails, the app posts a notification of its own
saying the answer wasn't sent and why, by [reason](#when-the-mac-cant-be-reached) when the Mac couldn't be reached. That
notification has the same `tb` as the first, so the Mac can still take it back, and the app's own category `tb.unsent`:
**Try again** sends the same answer, and **Open the question** opens it in the app. It has no buttons when trying again
can't help. The app never sends the answer again by itself.

### Taking one back

Once an item is handled anywhere, or put off, the Mac sends a background push (`apns-push-type: background`,
`apns-priority: 5`, no collapse id) to every phone it sent the alert to:

```json
{"aps": {"content-available": 1}, "tb": {"v": 1, "mac": "mac_5dQ0hZ7rTqWc", "withdraw": ["k_Vb81nXw2RkCq"]}}
```

The app removes delivered notifications whose `tb.mac` and `tb.key` match. iOS may delay a background push, and doesn't
deliver one to an app the owner force-quit. So on every `hello` the app also reads every page of `GET /phone/needs`,
then removes that Mac's `question`, `approve` and `broken` notifications whose keys aren't there. It leaves `broken`
ones for a release, or for planning that failed (`what: "plan"` with a null `ref`): those have no needs item.

- An item that comes back from being put off is sent again under the same key.
- `idle` is taken back when something runs, nothing is ready any more, or work hours end.
- `finished` is taken back if the goal is no longer finished. Otherwise it goes when the owner opens or clears it.
- `broken` for planning that failed is taken back when the plan is retried or dropped. For a release, it goes when the
  owner opens or clears it.

Payloads have no badge, since a Mac knows only its own count. The app sets the badge from every Mac's `needs`.

A token Apple calls bad or unregistered is dropped, and `push.state` is `refused` until the app sends a new one.

## Errors

Every error is `{"error": "<a sentence to show>", "code": "<code>"}`. The app acts on `code` and shows `error`. A code
it doesn't know is handled by its status. Where a reused route gives only a sentence, the phone port adds the code its
status has in this table: 400 `bad_request`, 403 `not_allowed`, 404 `not_found`, 409 `conflict`, 500 `failed`, 501 and
503 `unavailable`.

| Status | Code | Means | The app |
|---|---|---|---|
| 400 | `bad_request` | A field is missing, wrong or not listed | Shows it |
| 401 | `unsigned` | A signing header is missing or malformed | Shows it |
| 401 | `unpaired` | This Mac doesn't know this phone, or removed it | Forgets its keys for that Mac and offers to pair again |
| 401 | `bad_signature` | The signature doesn't match | Shows it |
| 401 | `clock` | The time is over 60 seconds off. Has `now`, in milliseconds | Corrects and sends once more |
| 401 | `replayed` | The nonce was used before | Shows it |
| 403 | `needs_face_id` | The Face ID signature is missing or wrong | Asks for Face ID and sends again |
| 403 | `software_key` | This Mac takes only Secure Enclave keys | Shows it |
| 403 | `bad_code` | The pairing code is wrong, expired or taken | Asks for a new code |
| 403 | `not_allowed` | Refused for another reason | Shows it |
| 404 | `not_listed` | No such route for a phone | Hides the feature, if the Mac is older |
| 404 | `not_found` | That task, goal or other thing isn't there | Drops it from its lists |
| 405 | `wrong_method` | Not `GET` or `POST`, or the other one | Shows it |
| 409 | `already_handled` | The item in `for` is no longer waiting. `error` says who handled it | Takes it off the list and says so |
| 409 | `backlog_match` | A new task looks like open backlog work. Has `matches` | Offers those |
| 409 | `request_id_reused` | The id was used for something else | Shows it |
| 409 | `conflict` | It can't be done in the state things are in | Shows it, with Retry |
| 413 | `too_big` | The body is over 256 KiB, or a file over 50 MiB | Shows it |
| 426 | `old_app` | The Mac no longer speaks the app's version | Says to update the app |
| 426 | `old_mac` | The app's version is newer than the Mac's | Uses `api` from the answer, or says to update the Mac |
| 429 | `slow_down` | Too many bad attempts. Has `Retry-After` | Waits that long |
| 500 | `failed` | The Mac failed | Shows it, with Retry |
| 501, 503 | `unavailable` | Something the action needs isn't running or is too old | Shows it, with Retry |

No answer at all means [the Mac can't be reached](#when-the-mac-cant-be-reached).

## Versions

The API version is one whole number, now `1`. The app sends the one a request is written for in `X-Phone-Api`. A Mac
speaks `min_api` to `api`; both are in `mac` and in 426 answers.

- **Newer Mac, older app.** New fields, event and push kinds, `can` values, report blocks, error codes and routes can
  come without a new number, so the app skips what it doesn't know. A change that would break an app gets a new number,
  and the Mac goes on speaking the old one until an app with the new one has been out for 90 days.
- **Newer app, older Mac.** The app speaks the highest version both know. `mac.features` names what was added since
  version 1's first release; the app hides what isn't there:
  `closed` (Closed today, and reopening a to-do), `reopen` (`POST /backlog/:id/reopen`), `held` (`GET /phone/needs/held`,
  its event, and `POST /tasks/:id/take-back`), `goal_filters` (`counts`, `group`, and `group`, `q` and `wave` on
  `GET /phone/tasks`), `stop_research` (`POST /ideas/:ref/stop`), `files` ([sending files](#sending-files)),
  `task_plans` (`as` and `copy` on `POST /phone/goal-plans`, `plan-as`, and editing and dropping a planned task) and
  `reply_files` ([files with a reply](#files-with-a-reply)).
- **No version in common.** 426, and the app says which side to update. Other Macs aren't affected.

A change to what's signed changes the first line (`taskboard-phone-v2`) and the API version together.

## Fixtures

Both sides test against these. They use made-up names and keys made for the tests; the private keys guard nothing.

| File | Has |
|---|---|
| [`routes.json`](phone-api/routes.json) | Every route a phone may use: method, path, whether it needs Face ID, whether `for` is required, its query or body fields and which are required |
| [`connection.json`](phone-api/connection.json) | A certificate and its fingerprint, addresses each build takes or refuses, Bonjour records that match or don't, and which way the app uses or the reason it gives |
| [`signing.json`](phone-api/signing.json) | The test keys, and requests with their lines to sign, signatures and the answer each gets: good ones, and one for each refusal that depends on the request itself |
| [`pairing.json`](phone-api/pairing.json) | The link, the request, the check number and each way the answer goes |
| [`stream.json`](phone-api/stream.json) | Raw stream text and the events it holds: a first connection, a replay, a reset, a keepalive and a removal |
| [`reads.json`](phone-api/reads.json) | A request and answer for every read |
| [`actions.json`](phone-api/actions.json) | A request and answer for every action |
| [`pushes.json`](phone-api/pushes.json) | Headers and payload for each kind and category, and a withdrawal |
| [`errors.json`](phone-api/errors.json) | An answer for every code, `too_big` and `slow_down` included |

After changing a request in `signing.json` or `pairing.json`, run `node docs/phone-api/sign.mjs` to work out its lines
and signatures again. `cargo test -p taskboardd --test it -- phone_contract::` checks that this file and the fixtures
agree.