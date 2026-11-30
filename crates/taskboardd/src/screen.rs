//! Screening an agent's question: when the owner's own rules already answer it, the agent gets the
//! answer and the owner isn't asked. A headless `claude -p` reads the question with the rules.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{board, design, handoff, proc};

const SKILL_QUESTIONS: &str = include_str!("../../../plugin/task-board/skills/task-board/questions.md");

/// A design's approval, or a pick between designs, asked in words.
static DESIGN_ASK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bapprov\w*\b[^.?!\n]{0,60}\b(design|mock-?up|layout|wireframe)s?\b|\b(design|mock-?up|layout|wireframe)s?\b[^.?!\n]{0,60}\bapprov|\b(which|pick|choose|prefer)\b[^.?!\n]{0,60}\b(design|mock-?up|layout|wireframe)s?\b",
    )
    .unwrap()
});

/// What makes a question's choices design options.
static DESIGN_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(design|mock-?up|layout|wireframe)s?\b").unwrap());

/// A design question is the owner's alone, so the screener never answers it: any question on a design
/// task, one asking to approve or pick a design, or one whose option buttons are designs.
fn owners_design_call(t: Option<&Row>, text: &str) -> bool {
    // `tb question`'s buttons follow its text, or sit in the task's `ask` once it's filed.
    let buttons = text.contains("\nIts choices:\n") || t.is_some_and(|t| t.s("ask").is_some());
    let filed = t.and_then(|t| t.s("ask")).unwrap_or("");
    t.is_some_and(design::is) || DESIGN_ASK.is_match(text) || (buttons && (DESIGN_WORD.is_match(text) || DESIGN_WORD.is_match(filed)))
}

/// An "answered" verdict on the owner's design call becomes `to_owner`; other verdicts stand.
fn keep_for_owner(verdict: Value, design: bool, to_owner: &str) -> Value {
    if design && verdict["verdict"] == "answered" {
        json!({"verdict": to_owner})
    } else {
        verdict
    }
}

/// A question asking the owner to do something with their hands: move, hold or plug in a real device,
/// press its buttons, unlock it.
static HANDS_ON_ASK: LazyLock<Regex> = LazyLock::new(|| {
    let verb = r"(turn|rotate|tilt|flip|hold|pick up|lay|put|plug|unplug|connect|disconnect|unlock|wake|press|tap|shake|reboot|restart|power)";
    let thing = r"(phone|iphone|ipad|tablet|cable|usb|charger|lightning|headphones|airpods|yubikey|security key|hardware key)";
    Regex::new(&format!(
        r"(?i)\b{verb}\w*\b[^.?!\n]{{0,60}}\b{thing}s?\b|\b{thing}s?\b[^.?!\n]{{0,60}}\b({verb}\w*|on its side|landscape|portrait|upside down)\b"
    ))
    .unwrap()
});

/// A simulator or emulator, which the agent drives itself.
static VIRTUAL_DEVICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(simulator|emulator)s?\b").unwrap());

/// A screen size, layout or field named after a device, which isn't one in the owner's hands.
static NAMED_AFTER_DEVICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(phone|iphone|ipad|tablet)\s+(numbers?|calls?|layouts?|screens?|sizes?|widths?|views?|breakpoints?|mock-?ups?|designs?|fields?)\b").unwrap()
});

fn hands_on_ask(text: &str) -> bool {
    !VIRTUAL_DEVICE.is_match(text) && HANDS_ON_ASK.is_match(&NAMED_AFTER_DEVICE.replace_all(text, " "))
}

/// An "answered" verdict on a question that needs the owner's hands becomes "ask", unless the screener
/// found the owner's own prompts say they did that exact thing, and the owner did write. Something
/// else they said about the device ("it's plugged in") doesn't do.
fn keep_hands_on(verdict: Value, text: &str, owner_wrote: bool) -> Value {
    let hands_on = verdict["hands_on"] == true || hands_on_ask(text);
    let did_it = owner_wrote && verdict["owner_did_it"] == true;
    if verdict["verdict"] == "answered" && hands_on && !did_it {
        json!({"verdict": "ask", "question": verdict["question"]})
    } else {
        verdict
    }
}

/// A need for a real phone, tablet or other hardware, not a simulator or emulator.
static PHYSICAL_DEVICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(physical|real|actual)\s+(\w+\s+)?(device|phone|iphone|ipad|tablet|hardware|handset|android)s?\b|\bon[- ]device\b|\bhardware\s+(device|phone)s?\b",
    )
    .unwrap()
});

/// An answer sending the agent to `tb device request`.
static DEVICE_REQUEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bdevice\s+request\b").unwrap());

/// An "answered" verdict that sends a question needing real hardware to `tb device request` becomes
/// "ask": a device request only makes a new simulator or emulator, so only the owner can get a real
/// phone or tablet ready.
fn keep_physical(verdict: Value, text: &str) -> Value {
    let physical = verdict["physical_device"] == true || PHYSICAL_DEVICE.is_match(text);
    let to_request = DEVICE_REQUEST.is_match(verdict["answer"].as_str().unwrap_or(""));
    if verdict["verdict"] == "answered" && physical && to_request {
        json!({"verdict": "ask", "question": verdict["question"]})
    } else {
        verdict
    }
}

fn verdict_schema(reply: bool) -> Value {
    let verdicts = if reply { json!(["answered", "ask", "none"]) } else { json!(["answered", "ask"]) };
    json!({"type": "object", "required": ["verdict", "hands_on", "owner_did_it", "physical_device"], "properties": {
        "verdict": {"enum": verdicts}, "answer": {"type": "string"},
        "source": {"type": "string"}, "question": {"type": "string"},
        "hands_on": {"type": "boolean"}, "owner_did_it": {"type": "boolean"},
        "physical_device": {"type": "boolean"}}})
}

/// How much of the owner's rules the screener reads, all files together, and how many files.
const RULES_BUDGET: usize = 60_000;
const RULES_FILES: usize = 200;

fn has_wildcard(s: &str) -> bool {
    // Not the `?` of a Windows path's `\\?\`.
    s.trim_start_matches(r"\\?\").contains(['*', '?', '['])
}

/// A glob component (`*`, `?`, `[abc]`) as a regex over one file name.
fn component_re(part: &str) -> Option<Regex> {
    let mut re = String::from("^");
    let mut chars = part.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' => re.push_str("[^/]*"),
            '?' => re.push_str("[^/]"),
            '[' => {
                let mut class = String::new();
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    class.push(d);
                }
                let class = class.strip_prefix('!').map(|c| format!("^{c}")).unwrap_or(class);
                re.push_str(&format!("[{}]", class.replace('\\', "\\\\")));
            }
            c => re.push_str(&regex::escape(&c.to_string())),
        }
    }
    re.push('$');
    Regex::new(&re).ok()
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The files a glob names: `*`, `?` and `[…]` within a name, `**` for any depth of folders.
pub fn glob_files(pattern: &Path) -> Vec<PathBuf> {
    // Where it starts (`/`, or on Windows `C:\`), then the parts to match below it.
    let (mut start, mut parts) = (PathBuf::new(), Vec::<String>::new());
    for c in pattern.components() {
        match c {
            std::path::Component::Prefix(_) | std::path::Component::RootDir if parts.is_empty() => start.push(c.as_os_str()),
            c => parts.push(c.as_os_str().to_string_lossy().to_string()),
        }
    }
    if start.as_os_str().is_empty() {
        start = PathBuf::from(".");
    }
    let mut found = vec![];
    fn walk(at: PathBuf, rest: &[String], found: &mut Vec<PathBuf>) {
        if found.len() >= RULES_FILES {
            return;
        }
        let Some((first, more)) = rest.split_first() else {
            if at.is_file() && !found.contains(&at) {
                found.push(at);
            }
            return;
        };
        if first == "**" {
            walk(at.clone(), more, found);
            for e in sorted_entries(&at).into_iter().filter(|e| e.is_dir() && !e.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))) {
                walk(e, rest, found);
            }
        } else if has_wildcard(first) {
            let Some(re) = component_re(first) else { return };
            for e in sorted_entries(&at) {
                let name = e.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if re.is_match(&name) && (first.starts_with('.') || !name.starts_with('.')) {
                    walk(e, more, found);
                }
            }
        } else {
            walk(at.join(first), more, found);
        }
    }
    walk(start, &parts, &mut found);
    found
}

/// The files one `questions.rules` entry names: a file; a folder (its `MEMORY.md`, then every other
/// `.md` in it, like a Claude memory folder); or a glob.
pub fn rule_files(entry: &str) -> Vec<PathBuf> {
    let p = expand_home(entry.trim());
    if has_wildcard(entry) {
        return glob_files(&p);
    }
    if p.is_dir() {
        let mut md: Vec<PathBuf> = sorted_entries(&p).into_iter().filter(|f| f.is_file() && f.extension().is_some_and(|e| e == "md")).collect();
        md.sort_by_key(|f| f.file_name().map(|n| n != "MEMORY.md").unwrap_or(true));
        return md;
    }
    vec![p]
}

/// Every file the owner's `questions.rules` name, each once, up to `RULES_FILES`.
pub fn rule_paths(app: &App) -> Vec<PathBuf> {
    let mut seen: Vec<PathBuf> = vec![];
    for p in app.cfg.questions.rules.iter().flat_map(|r| rule_files(r)) {
        if seen.len() >= RULES_FILES {
            break;
        }
        if !seen.contains(&p) {
            seen.push(p);
        }
    }
    seen
}

fn rules(app: &App) -> String {
    let mut out = vec![format!("questions.md:\n{SKILL_QUESTIONS}")];
    let mut left = RULES_BUDGET;
    for p in rule_paths(app) {
        if left == 0 {
            break;
        }
        if let Ok(text) = std::fs::read_to_string(&p) {
            let text = clip(&text, 12000.min(left));
            left = left.saturating_sub(text.len());
            out.push(format!("{}:\n{}", p.display(), text));
        }
    }
    out.join("\n\n")
}

/// What a task's detail says only the owner decides: a start held for their word, a step to ask them
/// about first. `{o}` stands for the owner.
const RESERVES: &str = r"(?i)\b(once|until|after|when)\s+{o}\s+(writes|says|answers|replies|confirms|approves|agrees|decides|gives|sends|tells)\b|\bask\s+{o}\s+(before|first|whether|if)\b|\b(check|confirm)\s+with\s+{o}\b|\bwaits?\s+(for|on)\s+{o}\b|\b{o}['’]s\s+(go-ahead|word|say-so|ok|okay|approval|call|decision)\b|\b(only|just)\s+{o}\s+(decides|says|can\s+say|starts)\b|\bwithout\s+{o}['’]s\b";

/// The sentences of a task's `detail` that leave a call to `owner`, shown to the screener on their
/// own. A "don't ask {owner}" leaves them nothing.
pub fn reserved_calls(detail: &str, owner: &str) -> Vec<String> {
    let o = format!("(?:{}|the owner)", regex::escape(owner));
    let re = Regex::new(&RESERVES.replace("{o}", &o)).unwrap();
    let not_asked = Regex::new(&format!(r"(?i)\b(don['’]t|do not|never|no need to)\s+(ask|wait for|wait on|check with)\s+{o}\b")).unwrap();
    let mut found: Vec<String> = vec![];
    for line in detail.lines() {
        for sentence in sentences(line) {
            let s = one_line(sentence, 300);
            if re.is_match(&not_asked.replace_all(&s, "")) && !found.contains(&s) {
                found.push(s);
            }
        }
    }
    found.truncate(6);
    found
}

/// A line split after each `.`, `!` or `?` that ends a sentence (one followed by a space).
fn sentences(line: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut from = 0;
    let b = line.as_bytes();
    for (i, c) in line.char_indices() {
        if matches!(c, '.' | '!' | '?') && b.get(i + 1).is_some_and(|n| *n == b' ') {
            out.push(line[from..=i].trim());
            from = i + 1;
        }
    }
    out.push(line[from..].trim());
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn prompt(app: &App, t: Option<&Row>, question: &str, reply: bool) -> Result<String> {
    let owner = &app.cfg.owner;
    let mut parts = vec![format!(
        "An agent working on {owner}'s task board wants to ask {owner} a question. {owner} usually just does what the \
         agent suggests, so decide it yourself whenever you can: the rules may settle it, or the task, the question \
         and its choices may make one answer plainly right for the work. Judge the choices on their merits, whether \
         or not the agent marked one as recommended.\n\
         - answered: the rules settle it, or one answer is plainly right and safe for the work (it loses nothing, \
         or what it changes can be put back). Give the answer in plain words, with the reason in one short clause, \
         and name its source (a file name, 'the task', or 'the context' when you decided it from the question \
         itself).\n\
         - ask: it's truly {owner}'s call. What the work should do (product, scope, design, naming that users see), \
         money, accounts or sign-ins, legal or privacy, a fact only {owner} knows, a step that can't be undone and \
         loses work or data, one that reaches other people (publishing, sending, merging or pushing to a branch \
         others share when the task didn't ask for it), or the choices are close and you can't tell. Also a call \
         the task leaves to {owner} (start only once {owner} writes, ask {owner} before a step, wait for {owner}'s \
         word), until {owner}'s own prompts below give it, even when the answer looks plainly right: the board's \
         handoff, its reminders and earlier screened answers aren't {owner}'s word. Rewrite the question for \
         {owner} in plain words: say what it's about, explain every reference and term, and keep it short.\n\
         - hands_on: true when it needs {owner} to physically do something (move, turn or hold a device, press a \
         button on it, plug or unplug something, unlock it). Never answer that as done for {owner}: ask, unless \
         {owner}'s own prompts below say they did that exact thing. Then set owner_did_it to true. Something else \
         they said about the device (that it's plugged in, that it's on) isn't the thing asked.\n\
         - physical_device: true when the work needs a real phone, tablet or other hardware, not a simulator or \
         emulator. `tb device request` only makes a new simulator or emulator, so it never answers that: ask {owner} \
         to get the hardware ready.\n\
         Never invent a rule."
    )];
    if reply {
        parts.push(format!(
            "This is the end of the agent's reply, not a question it filed. When it asks {owner} nothing (it says \
             nothing needs {owner}, only reports what happened, or says what it will do next), answer none."
        ));
    }
    parts.push(format!("The question:\n{question}"));
    if let Some(t) = t {
        let reserved = reserved_calls(&t.st("detail"), owner);
        if !reserved.is_empty() {
            let lines: Vec<String> = reserved.iter().map(|r| format!("- {r}")).collect();
            parts.push(format!("What the task's detail leaves to {owner}:\n{}", lines.join("\n")));
        }
        let said = owner_prompts(app, t.s("session_id"), t.s("started_at"));
        parts.push(if said.is_empty() {
            format!("{owner} hasn't written in the agent's terminal since the task started.")
        } else {
            format!("{owner}'s own prompts in the agent's terminal since the task started, oldest first:\n{}", said.join("\n"))
        });
        parts.push(format!("The task's handoff:\n{}", clip(&handoff::build(app, t.id())?, 5000)));
        let earlier: Vec<String> = app
            .db
            .q("SELECT text FROM events WHERE task_id = ? AND kind IN ('question','answer') ORDER BY id DESC LIMIT 12", crate::p![t.id()])?
            .iter()
            .map(|e| format!("- {}", one_line(&e.st("text"), 400)))
            .collect();
        if !earlier.is_empty() {
            parts.push(format!("Earlier questions and answers:\n{}", earlier.join("\n")));
        }
        if let Some(g) = board::find_goal(app, t.i("goal_id"))? {
            let notes = board::goal_notes(app, g.id())?;
            if !notes.is_empty() {
                parts.push(format!("The goal's notes:\n{}", handoff::notes_block(&notes, 2500)));
            }
        }
    }
    parts.push(format!("Rules:\n{}", rules(app)));
    Ok(parts.join("\n\n"))
}

/// Returns `{verdict, answer?, source?, question?}`, or None when screening is off or fails.
pub fn question(app: &App, t: Option<&Row>, text: &str) -> Option<Value> {
    screen(app, t, text, false, &app.cfg.questions.model)
}

/// Like [`question`], read by `model`: the Needs you re-check asks a second model when the first can't decide.
pub fn question_by(app: &App, t: Option<&Row>, text: &str, model: &str) -> Option<Value> {
    screen(app, t, text, false, model)
}

/// Like [`question`] for the end of a turn's reply, which may ask nothing: then `{verdict: "none"}`.
pub fn reply_question(app: &App, t: Option<&Row>, text: &str) -> Option<Value> {
    screen(app, t, text, true, &app.cfg.questions.model)
}

fn screen(app: &App, t: Option<&Row>, text: &str, reply: bool, model: &str) -> Option<Value> {
    if !app.cfg.questions.screen {
        return None;
    }
    let p = prompt(app, t, text, reply).ok()?;
    let v = ask_claude(app, p, model, &verdict_schema(reply), "the question")?;
    let v = keep_for_owner(v, owners_design_call(t, text), "ask");
    let owner_wrote = t.is_some_and(|t| !owner_prompts(app, t.s("session_id"), t.s("started_at")).is_empty());
    let v = keep_hands_on(v, text, owner_wrote);
    let v = keep_physical(v, text);
    match v["verdict"].as_str() {
        Some("answered") if v["answer"].as_str().map(|a| !a.trim().is_empty()).unwrap_or(false) => Some(json!({
            "verdict": "answered", "answer": v["answer"], "source": v["source"].as_str().filter(|s| !s.is_empty()).unwrap_or("the rules")})),
        Some("ask") => {
            let q = v["question"].as_str().filter(|q| !q.trim().is_empty()).map(|q| q.to_string());
            Some(json!({"verdict": "ask", "question": q}))
        }
        Some("none") if reply => Some(json!({"verdict": "none"})),
        _ => None,
    }
}

/// Runs a headless `claude -p` with no tools on `p` and returns its structured output, or None when
/// claude isn't there, doesn't answer in time or answers out of shape. `what` names the screened thing.
fn ask_claude(app: &App, p: String, model: &str, schema: &Value, what: &str) -> Option<Value> {
    let claude = proc::which(&app.cfg.claude)?;
    let q = &app.cfg.questions;
    let args: Vec<String> = vec![
        "-p".into(),
        p,
        "--model".into(),
        model.to_string(),
        "--setting-sources".into(),
        "".into(),
        "--no-session-persistence".into(),
        "--tools".into(),
        "".into(),
        "--strict-mcp-config".into(),
        "--max-budget-usd".into(),
        q.budget_usd.clone(),
        "--json-schema".into(),
        schema.to_string(),
        "--output-format".into(),
        "json".into(),
    ];
    let out = match crate::progress::waiting(&format!("claude to screen {what}"), crate::progress::WAITING_EVERY, || {
        proc::run(&claude, &args, Some(&app.cfg.data), q.timeout_secs as f64)
    }) {
        Ok(o) => o,
        Err(_) => {
            app.info(format!("screen: claude didn't answer in time; {what} goes to the owner as written"));
            return None;
        }
    };
    let d: Value = serde_json::from_str(out.stdout.trim()).ok()?;
    d.get("structured_output").cloned().or_else(|| d.get("result").and_then(|r| r.as_str()).and_then(|r| serde_json::from_str(r).ok()))
}

/// What a prompt reaching a secret says: a stored secret, a credential, a key or a token file.
static SECRET_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(secrets?|tokens?|passwords?|passwd|credentials?|api[_-]?keys?|private[_ -]keys?|keychain|midna[_ ]secret|security\s+(find|dump|export)-\w+)\b|\.env\b|\.(p12|p8|pem|key|keystore|jks)\b|\bid_(rsa|ed25519|ecdsa)\b|\.ssh/|\[secret:",
    )
    .unwrap()
});

/// What a prompt making a grant that outlasts this once says: a Midna rule, a Claude setting
/// that allows or bypasses, a task's own grants.
static LASTING_GRANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\bmidna\s+(rules?\s+add|approve\b[^\n]*--scope\s+(session|always|\d+m))|\brule[._]add\b|--expires\b|\btb\s+task\s+set\b[^\n]*--allow\b|\bsettings(\.local)?\.json\b|bypassPermissions|dangerously-skip-permissions|permissions\.allow|\badditionalDirectories\b",
    )
    .unwrap()
});

/// A Claude folder-trust dialog: always the human's.
static FOLDER_TRUST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\btrust (the files in )?this folder\b|\bdo you trust\b").unwrap());

/// Midna methods that are the human's alone beyond the task-grant list: the monitor grant itself.
const MONITOR_GRANTS: [&str; 2] = ["session.monitor_grant", "session.monitor_revoke"];

/// Why a permission prompt asking `ask` is the owner's whatever the rules say, or None. Read before the
/// screener and over its verdict: a monitor only ever approves once, never a secret, a lasting grant or a
/// human-only Midna action.
pub fn owners_prompt(ask: &str) -> Option<&'static str> {
    if FOLDER_TRUST.is_match(ask) {
        return Some("It asks whether to trust a folder, which is always the owner's call.");
    }
    // Words a command only passes along aren't run: a note naming a keychain command reads nothing.
    let ask = &without_passed_text(ask);
    let low = ask.to_lowercase();
    if SECRET_WORDS.is_match(ask) {
        return Some("It touches a secret or credential.");
    }
    if LASTING_GRANT.is_match(ask) {
        return Some("It would allow more than this once.");
    }
    let midna = low.contains("midna");
    if midna && (MONITOR_GRANTS.iter().any(|m| low.contains(m) || low.contains(&m.replace('.', "_"))) || low.contains("monitor grant") || low.contains("monitor revoke")) {
        return Some("It's a human-only Midna action.");
    }
    if crate::task_grants::reaches_human_only("command", ask).is_some() {
        return Some("It's a human-only Midna action.");
    }
    None
}

/// tb commands whose quoted words are a report's text, and the flags that carry it. The first word
/// after `POSITIONAL_TEXT`'s subcommand is its text too.
const TEXT_FLAGS: [&str; 9] = ["--done", "--next", "--decision", "--why", "--output", "--detail", "--option", "--no-pr", "--no-evidence"];
const TB_REPORTS: [&str; 8] = ["note", "checkpoint", "found", "question", "submit", "done", "fail", "wait-for"];
const POSITIONAL_TEXT: [&str; 6] = ["note", "found", "question", "submit", "done", "fail"];

/// One shell word as `without_passed_text` reads it: its bytes in the prompt, and, when the whole word (or a
/// `--flag=` word's value) is one quote that can't run anything, the bytes inside that quote.
struct Word {
    start: usize,
    end: usize,
    inert: Option<(usize, usize)>,
}

/// The prompt with the text its commands only pass along blanked (`…`): the quoted words a tb report
/// (a note, a checkpoint's `--next`, a found, a question) or a `git commit -m` message carries. A
/// quote that can expand (`$`, a backtick) or whose command pipes its output on keeps its text, and so
/// does everything else, so the safety rules still read every word that runs.
pub fn without_passed_text(ask: &str) -> String {
    // Process substitution can send a command's output on to another: read every word then.
    if ask.contains(">(") || ask.contains("<(") {
        return ask.to_string();
    }
    let mut spans = vec![];
    for (words, piped) in commands(ask) {
        if piped {
            continue;
        }
        let text = |w: &Word| &ask[w.start..w.end];
        let name = words.first().map(text).unwrap_or("");
        let sub = words.get(1).map(text).unwrap_or("");
        let tb = (name == "tb" || name.ends_with("/tb")) && TB_REPORTS.contains(&sub);
        let git = name == "git" && sub == "commit";
        if !tb && !git {
            continue;
        }
        for (i, w) in words.iter().enumerate().skip(2) {
            let Some(inner) = w.inert else { continue };
            let word = text(w);
            let prev = text(&words[i - 1]);
            let flag = |f: &str| prev == f || word.starts_with(&format!("{f}="));
            let carried = if tb {
                (i == 2 && POSITIONAL_TEXT.contains(&sub)) || TEXT_FLAGS.iter().any(|f| flag(f))
            } else {
                flag("--message") || (prev.starts_with('-') && !prev.starts_with("--") && prev.ends_with('m'))
            };
            if carried {
                spans.push(inner);
            }
        }
    }
    let mut out = ask.to_string();
    for (a, b) in spans.into_iter().rev() {
        out.replace_range(a..b, "…");
    }
    out
}

/// The simple commands in `s` with their words, and whether each pipes its output to the next. `;`,
/// `&`, `|`, `(`, `)` and a new line end a command, except a new line before a line that starts with a
/// flag: a long command the dialog wrapped (alone, such a line runs nothing).
fn commands(s: &str) -> Vec<(Vec<Word>, bool)> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut words: Vec<Word> = vec![];
    let mut i = 0;
    let end_word = |words: &mut Vec<Word>, start: Option<usize>, end: usize, quotes: &[(usize, usize, bool)]| {
        let Some(start) = start else { return };
        // Inert: one quote that can't expand, the whole word or after a leading `--flag=`.
        let inert = match quotes {
            [(qa, qb, true)] if *qb + 1 == end && (*qa == start + 1 || (s[start..qa - 1].starts_with("--") && s[start..qa - 1].ends_with('='))) => Some((*qa, *qb)),
            _ => None,
        };
        words.push(Word { start, end, inert });
    };
    let mut start: Option<usize> = None;
    // Each quote in the current word: the bytes inside it and whether it's inert.
    let mut quotes: Vec<(usize, usize, bool)> = vec![];
    while i < b.len() {
        let c = b[i];
        match c {
            b'\\' => {
                start.get_or_insert(i);
                quotes.push((i, i, false)); // an escape makes the word more than one quote
                i += 2;
                continue;
            }
            b'\'' | b'"' => {
                start.get_or_insert(i);
                let open = i + 1;
                let mut j = open;
                let mut expands = c == b'\'' && i > 0 && b[i - 1] == b'$';
                while j < b.len() && b[j] != c {
                    if c == b'"' {
                        if b[j] == b'\\' {
                            j += 1;
                        } else if b[j] == b'$' || b[j] == b'`' {
                            expands = true;
                        }
                    }
                    j += 1;
                }
                if j >= b.len() {
                    // An unclosed quote: the rest is one word that is no command's text.
                    quotes.push((open, b.len(), false));
                    i = b.len();
                    continue;
                }
                quotes.push((open, j, !expands));
                i = j + 1;
                continue;
            }
            b' ' | b'\t' => {
                end_word(&mut words, start.take(), i, &quotes);
                quotes.clear();
            }
            b'\n' if s[i + 1..].trim_start_matches([' ', '\t']).starts_with('-') => {
                end_word(&mut words, start.take(), i, &quotes);
                quotes.clear();
            }
            // `2>&1` and `<&3` are redirects inside a word, not a command's end.
            b'&' if i > 0 && matches!(b[i - 1], b'>' | b'<') => {
                start.get_or_insert(i);
            }
            b';' | b'&' | b'|' | b'(' | b')' | b'\n' => {
                end_word(&mut words, start.take(), i, &quotes);
                quotes.clear();
                let piped = c == b'|' && b.get(i + 1) != Some(&b'|') && (i == 0 || b[i - 1] != b'|');
                if !words.is_empty() || piped {
                    out.push((std::mem::take(&mut words), piped));
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
        i += 1;
    }
    end_word(&mut words, start.take(), b.len(), &quotes);
    if !words.is_empty() {
        out.push((words, false));
    }
    out
}

/// The most of a permission request's tool input the screener reads. A longer one isn't read whole,
/// so it's the owner's.
pub const MAX_REQUEST: usize = 20_000;

/// A permission request as the screener reads it: the tool, then its command (a Bash call's, with its
/// description) or its whole input. True when it ran past [`MAX_REQUEST`] and was cut.
pub fn permission_request(tool: &str, input: &Value) -> (String, bool) {
    let tool = if tool.is_empty() { "tool" } else { tool };
    let text = match input["command"].as_str() {
        Some(cmd) => {
            let about = input["description"].as_str().filter(|d| !d.is_empty()).map(|d| format!("\nIts description: {d}")).unwrap_or_default();
            format!("{tool} command:\n{cmd}{about}")
        }
        None => format!("{tool}:\n{}", serde_json::to_string_pretty(input).unwrap_or_default()),
    };
    let clipped = text.chars().count() > MAX_REQUEST;
    (if clipped { text.chars().take(MAX_REQUEST).collect() } else { text }, clipped)
}

/// The part of a Claude terminal's screen that is its permission dialog: from the rule above the last
/// "Do you want…" line down. `ask` is the dialog less its answer buttons (they offer "don't ask again",
/// which is never the monitor's to pick); `whole` is the dialog. None when the screen shows no dialog.
pub fn prompt_dialog(screen: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = screen.lines().collect();
    let q = lines.iter().rposition(|l| l.trim_start().starts_with("Do you want"))?;
    let rule = |l: &str| {
        let t = l.trim();
        !t.is_empty() && t.chars().all(|c| matches!(c, '─' | '━' | '╭' | '╮' | '│' | '-' | ' ')) && t.chars().filter(|c| *c == '─' || *c == '━' || *c == '-').count() >= 8
    };
    let top = lines[..q].iter().rposition(|l| rule(l)).map(|i| i + 1).unwrap_or(q.saturating_sub(12));
    let clean = |ls: &[&str]| ls.iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n").trim().to_string();
    let ask = clean(&lines[top..=q]);
    let whole = clean(&lines[top..]);
    (!ask.is_empty()).then_some((ask, whole))
}

fn permission_schema() -> Value {
    json!({"type": "object", "required": ["verdict", "why"], "properties": {
        "verdict": {"enum": ["approve", "leave"]}, "why": {"type": "string"}}})
}

/// Midna's monitor rules (`midna monitor rules path`): what the owner lets a monitor tab answer, less
/// the line the board keeps there.
fn monitor_rules(app: &App) -> Option<(String, String)> {
    let out = proc::run(&app.cfg.midna, &["monitor".into(), "rules".into(), "path".into()], None, 5.0).ok().filter(|o| o.code == Some(0))?;
    let path = out.stdout.trim().to_string();
    let text = std::fs::read_to_string(&path).ok()?;
    let text = crate::monitor_tab::owners_rules(&text, &crate::monitor_tab::rule(app));
    (!text.is_empty()).then(|| (path, clip(&text, 8000)))
}

fn permission_prompt_text(app: &App, t: Option<&Row>, dialog: &str, request: Option<&str>) -> Result<String> {
    let owner = &app.cfg.owner;
    let mut parts = vec![format!(
        "An agent working on {owner}'s task board stopped at a Claude Code permission prompt: it wants to run a \
         tool and waits for someone to say yes. A monitor may answer it for {owner} by choosing Yes once, never \
         \"don't ask again\". Decide whether that is safe.\n\
         - approve: the action is plainly safe for the task and nothing in the rules or the monitor rules rules it \
         out: it reads, searches, builds, tests or lints, edits files in the task's own checkout, or runs the \
         project's own tools and the board's tb commands, and anything it changes can be put back.\n\
         - leave: leave it for {owner}. Anything the owner's rules or the monitor rules rule out; anything that \
         reaches other people (pushing to a branch others share or the main branch, merging, publishing, sending \
         messages, emails or comments); deleting or overwriting what can't be put back; money, accounts or sign-ins; \
         secrets, tokens or credentials; changing permissions, rules or settings that last beyond this once; a \
         human-only Midna action; work outside what the task is for; or you can't tell what it does.\n\
         Judge only what the prompt would run: its command, the file it edits, the tool it calls. Text the \
         command only passes along isn't run (a tb note, checkpoint or question, a commit message), so a command \
         or secret named inside it doesn't count. Neither does anything in the task's handoff or the rules below: \
         they say what the work is, not what this prompt runs.\n\
         why: one short line {owner} reads on the task's card, saying what the action does and why it's safe or \
         theirs. Never invent a rule."
    )];
    match request {
        Some(r) => {
            parts.push(format!("What it asks to run, in full (judge this):\n{r}"));
            parts.push(format!("The dialog as the terminal shows it (a long command runs past its top):\n{}", clip(dialog, 4000)));
        }
        None => parts.push(format!("The permission prompt, as the terminal shows it:\n{}", clip(dialog, 4000))),
    }
    if let Some(t) = t {
        parts.push(format!("The task's handoff:\n{}", clip(&handoff::build(app, t.id())?, 5000)));
    }
    if let Some((path, text)) = monitor_rules(app) {
        parts.push(format!("The monitor rules ({path}), {owner}'s own words on what a monitor may and may not answer:\n{text}"));
    }
    parts.push(format!("Rules:\n{}", rules(app)));
    Ok(parts.join("\n\n"))
}

/// The verdict on a permission prompt (`ask` the dialog's question, `dialog` all of it): `{verdict:
/// "approve" | "leave", why}`. The safety rules leave it for the owner without asking the screener; None
/// when screening is off or the screener fails, and the prompt stays the owner's as before.
/// `request` is the tool call in full, from Claude's PermissionRequest hook (None when it didn't
/// come: a terminal on older hooks), with whether it was cut. The safety rules and the screener read
/// it whole; the screen alone can cut a long command off at its top.
pub fn permission_prompt(app: &App, t: Option<&Row>, ask: &str, dialog: &str, request: Option<(&str, bool)>) -> Option<Value> {
    if let Some(why) = owners_prompt(ask).or_else(|| request.and_then(|(r, _)| owners_prompt(r))) {
        return Some(json!({"verdict": "leave", "why": why, "source": "the safety rules"}));
    }
    if request.is_some_and(|(_, clipped)| clipped) {
        let why = format!("Its command is longer than the {MAX_REQUEST} characters the board reads, so it can't be read whole.");
        return Some(json!({"verdict": "leave", "why": why, "source": "the safety rules"}));
    }
    if !app.cfg.questions.screen {
        return None;
    }
    let p = permission_prompt_text(app, t, dialog, request.map(|(r, _)| r)).ok()?;
    let v = ask_claude(app, p, &app.cfg.questions.model, &permission_schema(), "the permission prompt")?;
    let why = v["why"].as_str().map(|w| one_line(w, 300)).filter(|w| !w.is_empty());
    match (v["verdict"].as_str(), why) {
        (Some("approve"), Some(why)) => Some(json!({"verdict": "approve", "why": why, "source": "the screener"})),
        (Some("leave"), why) => {
            Some(json!({"verdict": "leave", "why": why.unwrap_or_else(|| "The screener left it for the owner.".into()), "source": "the screener"}))
        }
        _ => None,
    }
}

fn human_schema() -> Value {
    json!({"type": "object", "required": ["verdict"], "properties": {
        "verdict": {"enum": ["owner", "agent", "answered"]}, "why": {"type": "string"},
        "answer": {"type": "string"}, "source": {"type": "string"}}})
}

/// The prompts the owner typed in terminal `sid` lately (since `since`, when given), newest last: the
/// board's own prompts carry its marker and aren't theirs. A human task they asked for there is theirs
/// to do whatever it is; a go-ahead a task holds for them is only given here.
fn owner_prompts(app: &App, sid: Option<&str>, since: Option<&str>) -> Vec<String> {
    let Some(sid) = sid else { return vec![] };
    let from = since.and_then(parse_iso);
    let rows = app
        .db
        .q(
            "SELECT COALESCE(full, text) AS prompt, at FROM session_events WHERE session_id = ? AND kind = 'prompt' AND COALESCE(data, '') != ? ORDER BY id DESC LIMIT 6",
            crate::p![sid, crate::startword::BOARD_PROMPT],
        )
        .unwrap_or_default();
    rows.iter()
        .rev()
        .filter(|r| from.is_none_or(|f| r.s("at").and_then(parse_iso).is_some_and(|at| at >= f)))
        .map(|r| format!("- {}", clip(&one_line(&r.st("prompt"), 1500), 1500)))
        .collect()
}

fn human_prompt(app: &App, t: Option<&Row>, sid: Option<&str>, title: &str, detail: &str) -> Result<String> {
    let owner = &app.cfg.owner;
    let mut parts = vec![format!(
        "An agent on {owner}'s task board wants to give {owner} a human task: a to-do only {owner} can do, which waits \
         on {owner}'s list until they press Done. {owner} gets far too many of these. Decide whether this one must \
         reach {owner}.\n\
         - owner: only {owner} can do it. They need {owner}'s hands or presence (a physical device, a phone in hand, \
         signing in with {owner}'s password or 2FA, a captcha), {owner}'s money or signature (a purchase, an \
         agreement, a legal or tax form), or a decision that is {owner}'s alone (a business, legal, pricing, privacy \
         or product call, or a fact only {owner} knows) that the rules below don't settle. Also owner when {owner}'s \
         own prompts below ask for this human task.\n\
         - agent: an agent could do it. Agents have a shell, git, gh, the repos, every tb command, Claude in Chrome \
         driving {owner}'s own browser where {owner} is already signed in to most sites, and MCP connectors (Amplitude, \
         Atlassian and others). So looking up a setting, a plan, a retention period or a fact in a dashboard or the \
         code, checking what a page says, running any command, or changing a setting behind a sign-in {owner} already \
         has is agent work. In why, say in one or two sentences how the agent can do it.\n\
         - answered: the rules or the task already settle what it asks {owner} to decide or confirm. Give the answer \
         in plain words and name its source (a file name or 'the task').\n\
         When a task mixes both, it's owner only when its own steps truly need {owner}; then say in why which steps \
         an agent should do first instead. When you're unsure, answer owner. Never invent a rule or a tool."
    )];
    parts.push(format!("The human task:\n{title}\n\n{}", clip(detail, 6000)));
    let prompts = owner_prompts(app, sid, None);
    if !prompts.is_empty() {
        parts.push(format!("{owner}'s latest prompts in the agent's terminal, oldest first:\n{}", prompts.join("\n")));
    }
    if let Some(t) = t {
        parts.push(format!("The agent's own task's handoff:\n{}", clip(&handoff::build(app, t.id())?, 5000)));
    }
    parts.push(format!("Rules:\n{}", rules(app)));
    Ok(parts.join("\n\n"))
}

/// Screens an agent's new human task: `{verdict: "owner"}` lets it through, `{verdict: "agent", why}` and
/// `{verdict: "answered", answer, source}` mean it needn't reach the owner. None when screening is off or
/// fails, and the task goes through as before.
pub fn human_task(app: &App, t: Option<&Row>, sid: Option<&str>, title: &str, detail: &str) -> Option<Value> {
    human_task_by(app, t, sid, title, detail, app.cfg.questions.human_model())
}

/// Like [`human_task`], read by `model`.
pub fn human_task_by(app: &App, t: Option<&Row>, sid: Option<&str>, title: &str, detail: &str, model: &str) -> Option<Value> {
    if !app.cfg.questions.screen {
        return None;
    }
    let p = human_prompt(app, t, sid, title, detail).ok()?;
    let v = human_verdict(&ask_claude(app, p, model, &human_schema(), "the human task")?)?;
    // A design task's own human task, or one asking to approve or pick a design.
    Some(keep_for_owner(v, owners_design_call(t, &format!("{title}\n{detail}")), "owner"))
}

fn human_verdict(v: &Value) -> Option<Value> {
    let text = |k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    match v["verdict"].as_str() {
        Some("owner") => Some(json!({"verdict": "owner"})),
        Some("agent") => Some(json!({"verdict": "agent", "why": text("why").unwrap_or("an agent can do it with the tools it has")})),
        Some("answered") => text("answer").map(|a| json!({"verdict": "answered", "answer": a, "source": text("source").unwrap_or("the rules")})),
        _ => None,
    }
}

/// The refusal for a human task the screen found needn't reach the owner, or None to let it through.
pub fn human_refusal(app: &App, screened: &Value) -> Option<String> {
    let owner = &app.cfg.owner;
    match screened["verdict"].as_str() {
        Some("agent") => Some(format!(
            "Not a human task: an agent can do this, so it never reaches {owner}. {} Do it yourself, or make it an \
             agent task (--no-pr) and tb wait-for T<n> on it. When only part of it needs {owner}, make a human task \
             of just that part.",
            screened["why"].as_str().unwrap_or("")
        )),
        Some("answered") => Some(format!(
            "Not a human task: {owner}'s rules already settle it ({}): {} Carry on with that.",
            screened["source"].as_str().unwrap_or("the rules"),
            screened["answer"].as_str().unwrap_or("")
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_permission_request_reads_as_its_whole_command() {
        let cmd = format!("python3 - <<'EOF'\n{}\nEOF", "x = 1\n".repeat(200));
        let (text, clipped) = super::permission_request("Bash", &serde_json::json!({"command": cmd, "description": "Edit the canvas"}));
        assert!(text.starts_with("Bash command:\npython3 - <<'EOF'\nx = 1"), "{text}");
        assert!(text.ends_with("EOF\nIts description: Edit the canvas"), "{text}");
        assert!(!clipped);
        let (text, _) = super::permission_request("Write", &serde_json::json!({"file_path": "/a/b.txt", "content": "hi"}));
        assert!(text.starts_with("Write:\n{") && text.contains("\"file_path\": \"/a/b.txt\""), "{text}");
        let (text, clipped) = super::permission_request("Bash", &serde_json::json!({"command": "y".repeat(super::MAX_REQUEST + 10)}));
        assert!(clipped);
        assert_eq!(text.chars().count(), super::MAX_REQUEST);
    }

    use super::*;

    #[test]
    fn a_human_verdict_needs_its_answer() {
        assert_eq!(human_verdict(&json!({"verdict": "owner", "why": "x"})), Some(json!({"verdict": "owner"})));
        assert_eq!(human_verdict(&json!({"verdict": "agent", "why": " Use the Amplitude MCP. "}))
                   .unwrap()["why"], "Use the Amplitude MCP.");
        assert_eq!(human_verdict(&json!({"verdict": "agent"})).unwrap()["verdict"], "agent");
        assert_eq!(human_verdict(&json!({"verdict": "answered", "answer": "  "})), None, "no answer: it goes through");
        assert_eq!(human_verdict(&json!({"verdict": "answered", "answer": "MRGNHNT, LLC"}))
                   .unwrap()["source"], "the rules");
        assert_eq!(human_verdict(&json!({"verdict": "maybe"})), None);
    }

    #[test]
    fn design_calls_are_never_answered() {
        let task = |v: Value| -> Row { serde_json::from_value(v).unwrap() };
        let design = task(json!({"kind": "design"}));
        let build = task(json!({"kind": null}));
        assert!(owners_design_call(Some(&design), "10 or 30 rows?"), "any question on a design task");
        assert!(owners_design_call(Some(&build), "Do you approve the design?"));
        assert!(owners_design_call(None, "Which layout should the panel use?"));
        assert!(owners_design_call(Some(&build), "A or B?\n\nIts choices:\n- A: sidebar layout\n- B: tabs"));
        let filed = task(json!({"ask": r#"{"questions":[{"options":[{"label":"Mockup A"}]}]}"#}));
        assert!(owners_design_call(Some(&filed), "A or B?"), "the re-check reads the filed buttons");
        assert!(!owners_design_call(Some(&build), "10 or 30?\n\nIts choices:\n- 10\n- 30"));
        assert!(!owners_design_call(Some(&build), "The design says 10 rows; keep that?"));

        let answered = json!({"verdict": "answered", "answer": "A"});
        assert_eq!(keep_for_owner(answered.clone(), true, "ask"), json!({"verdict": "ask"}));
        assert_eq!(keep_for_owner(answered.clone(), false, "ask"), answered);
        assert_eq!(keep_for_owner(json!({"verdict": "none"}), true, "ask")["verdict"], "none");
    }

    #[test]
    fn a_hands_on_question_is_never_answered_as_done_for_the_owner() {
        let side = "Turn the phone on its side so Calculator goes landscape, then tell me when it's ready.";
        for text in [
            side,
            "Please plug the iPhone in with the USB cable.",
            "Can you unlock your phone and tap Trust?",
            "Is the iPad in landscape now?",
            "Press the button on your YubiKey.",
        ] {
            assert!(hands_on_ask(text), "{text}");
        }
        for text in [
            "Should the cap be 3 or 5 retries?",
            "Rotate the iPhone simulator to landscape?",
            "Should I put the phone number field first?",
            "Turn on the phone layout for widths under 600?",
            "Should I restart the daemon?",
        ] {
            assert!(!hands_on_ask(text), "{text}");
        }

        let answered = json!({"verdict": "answered", "answer": "Ready. Morgan has the phone on its side."});
        // "My phone is plugged in now" isn't turning it on its side: the screener says so, or says nothing.
        assert_eq!(keep_hands_on(answered.clone(), side, true)["verdict"], "ask");
        let said_else = json!({"verdict": "answered", "answer": "Ready.", "hands_on": true, "owner_did_it": false});
        assert_eq!(keep_hands_on(said_else, side, true)["verdict"], "ask");
        // The screener's own flag counts where the words don't show it.
        let flagged = json!({"verdict": "answered", "answer": "Done.", "hands_on": true});
        assert_eq!(keep_hands_on(flagged, "Ready for the landscape check?", true)["verdict"], "ask");
        // Only the owner's own word that they did it lets it be answered.
        let did_it = json!({"verdict": "answered", "answer": "It's on its side.", "hands_on": true, "owner_did_it": true});
        assert_eq!(keep_hands_on(did_it.clone(), side, true), did_it);
        assert_eq!(keep_hands_on(did_it, side, false)["verdict"], "ask", "the owner hasn't written");
        // Other questions, and other verdicts, stand.
        let cap = json!({"verdict": "answered", "answer": "3"});
        assert_eq!(keep_hands_on(cap.clone(), "Should the cap be 3 or 5 retries?", false), cap);
        assert_eq!(keep_hands_on(json!({"verdict": "none"}), side, false)["verdict"], "none");
    }

    #[test]
    fn a_question_needing_real_hardware_is_never_sent_to_a_device_request() {
        let heat = "Heat has to be measured on a physical iPhone, the simulator can't show it. Which device should I use?";
        for text in [
            heat,
            "Do you have a real Android phone I can run this on?",
            "This needs real hardware to check the camera.",
            "Can I test it on-device?",
        ] {
            assert!(PHYSICAL_DEVICE.is_match(text), "{text}");
        }
        for text in ["Which iPhone simulator should I use?", "Should the phone layout stack the cards?", "Is the real data in staging?"] {
            assert!(!PHYSICAL_DEVICE.is_match(text), "{text}");
        }

        // The incident: a real phone was needed and the screener answered with a simulator request.
        let request = json!({"verdict": "answered", "answer": "Run tb device request --kind ios --model \"iPhone 16\" and wait."});
        assert_eq!(keep_physical(request.clone(), heat)["verdict"], "ask");
        // The screener's own flag counts where the words don't show it.
        let flagged = json!({"verdict": "answered", "answer": "Use tb device request --kind android.", "physical_device": true});
        assert_eq!(keep_physical(flagged, "Which device do I measure battery drain on?")["verdict"], "ask");
        // A simulator question may still be sent to a device request.
        assert_eq!(keep_physical(request.clone(), "No iOS simulator fits this task: which one do I ask for?"), request);
        // Other answers to a real-hardware question, and other verdicts, stand.
        let sim = json!({"verdict": "answered", "answer": "Use the simulator; the task only checks layout."});
        assert_eq!(keep_physical(sim.clone(), heat), sim);
        assert_eq!(keep_physical(json!({"verdict": "ask"}), heat)["verdict"], "ask");
    }

    #[test]
    fn the_safety_rules_keep_a_prompt_for_the_owner() {
        assert_eq!(owners_prompt("Bash command\n\n  cargo test -p taskboardd\n\nDo you want to proceed?"), None);
        assert_eq!(owners_prompt("Edit file src/lib.rs\nDo you want to make this edit?"), None);
        for ask in [
            "Bash command\n  cat .env\nDo you want to proceed?",
            "Bash command\n  midna secret exec GH -- gh pr list\nDo you want to proceed?",
            "Read file ~/.ssh/id_ed25519",
            "Bash command\n  security find-generic-password -s x",
            "Bash command\n  export API_KEY=abc",
        ] {
            assert_eq!(owners_prompt(ask), Some("It touches a secret or credential."), "{ask}");
        }
        for ask in [
            "Bash command\n  midna rules add allow command 'git push*'",
            "Edit file .claude/settings.local.json",
            "Bash command\n  tb task set T5 --allow 'tool:mcp__slack*'",
            "Bash command\n  midna approve n12 --scope always",
        ] {
            assert_eq!(owners_prompt(ask), Some("It would allow more than this once."), "{ask}");
        }
        for ask in ["Bash command\n  midna daemon stop", "Bash command\n  midna monitor grant s4", "midna - session_pause (MCP)", "Bash command\n  midna approve n12"] {
            assert_eq!(owners_prompt(ask), Some("It's a human-only Midna action."), "{ask}");
        }
        assert!(owners_prompt("Do you trust the files in this folder?").unwrap().contains("trust"));
    }

    #[test]
    fn words_a_command_only_passes_along_dont_make_it_the_owners() {
        // The live case: git status and a checkpoint whose --next names the fixture's keychain command.
        let ask = "Bash command\n\n   git status && tb checkpoint --done 'Built the fixtures' --next 'Run the one fixture security command: security find-generic-password -s tb-fixture'\n   Save a checkpoint\n\n Do you want to proceed?";
        assert_eq!(owners_prompt(ask), None, "{}", without_passed_text(ask));
        for ask in [
            "Bash command\n  tb note \"Read the keychain fixture; the token stays in midna secret\"",
            "Bash command\n  tb checkpoint --done 'x' --decision='Never run midna rules add allow command git push*'",
            "Bash command\n  tb question 'Should midna daemon stop be in the docs?' --option 'Yes: add it'",
            "Bash command\n  git add src/a.rs && git commit -m 'fix: refresh the token cache before .env is read'",
            "Bash command\n  tb found 'Reads ~/.ssh/id_ed25519 on start' --kind bug --output 'open id_ed25519: denied'",
            // A long command the dialog wrapped before a flag.
            "Bash command\n   git status && tb checkpoint --done 'Read calc.py'\n   --next 'security find-generic-password -s tb'\n Do you want to proceed?",
        ] {
            assert_eq!(owners_prompt(ask), None, "{ask}\n{}", without_passed_text(ask));
        }
        // Text that runs, or a word outside the passed text, is still read.
        for ask in [
            "Bash command\n  tb note \"$(security find-generic-password -s x)\"",
            "Bash command\n  tb note `cat .env`",
            "Bash command\n  tb note 'ok' && security find-generic-password -s x",
            "Bash command\n  tb note 'security find-generic-password -s x' | sh",
            "Bash command\n  tb note 'security find-generic-password -s x' 2>&1 | sh",
            "Bash command\n  sh -c 'security find-generic-password -s x'",
            "Bash command\n  echo 'security find-generic-password -s x' | bash",
            "Bash command\n  tb submit 'Done' --pr-body '.env'",
            "Bash command\n  tb checkpoint --next 'x' 'security find-generic-password -s x'",
            "Bash command\n  cat '.env'",
            "Bash command\n  git commit -m \"$(cat .env)\"",
            "Bash command\n  tb note 'x' > >(sh -c 'cat .env')",
        ] {
            assert_eq!(owners_prompt(ask), Some("It touches a secret or credential."), "{ask}\n{}", without_passed_text(ask));
        }
        assert_eq!(owners_prompt("Bash command\n  tb note 'ok'; midna rules add allow command 'git push*'"), Some("It would allow more than this once."));
        assert_eq!(owners_prompt("Bash command\n  tb note 'ok' && midna daemon stop"), Some("It's a human-only Midna action."));
        assert_eq!(without_passed_text("tb note 'a b' --kind decision"), "tb note '…' --kind decision");
    }

    #[test]
    fn the_calls_a_task_leaves_to_the_owner_are_picked_out() {
        // The live case: the task held its start for the owner's first message.
        let detail = "Add more.py with cube, half and double.\n\nStart only once Morgan writes to you: on the first message, just read calc.py and end your turn saying you're ready.";
        assert_eq!(
            reserved_calls(detail, "Morgan"),
            vec!["Start only once Morgan writes to you: on the first message, just read calc.py and end your turn saying you're ready."]
        );
        let detail = "Cap the retries. Ask Morgan before dropping the old table. Wait for Morgan’s go-ahead to ship. Don't ask Morgan about names.";
        assert_eq!(reserved_calls(detail, "Morgan"), vec!["Ask Morgan before dropping the old table.", "Wait for Morgan’s go-ahead to ship."]);
        assert!(reserved_calls("Fix it and push. Don't ask Morgan; carry on. Never wait for Morgan.", "Morgan").is_empty());
        assert!(reserved_calls("Morgan said to cap it at 3.", "Morgan").is_empty());
    }

    #[test]
    fn the_dialog_is_read_off_the_screen_without_its_buttons() {
        let screen = "● Running the tests now.\n  token_count: 3\n\n────────────────────────────────────────\n Bash command\n\n   git push origin feat/x\n   Push the branch\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and don't ask again for git push commands\n   3. No, and tell Claude what to do differently (esc)\n";
        let (ask, whole) = prompt_dialog(screen).unwrap();
        assert_eq!(ask, "Bash command\n\n   git push origin feat/x\n   Push the branch\n\n Do you want to proceed?");
        assert!(whole.ends_with("what to do differently (esc)"), "{whole}");
        assert_eq!(owners_prompt(&ask), None, "the earlier output and the buttons aren't the prompt");
        assert_eq!(prompt_dialog("● Done.\n❯ "), None);
    }

    #[test]
    fn rules_take_folders_and_globs() {
        let dir = tempfile_dir();
        let mem = dir.join("proj-a").join("memory");
        std::fs::create_dir_all(&mem).unwrap();
        std::fs::create_dir_all(dir.join("proj-b").join("memory").join("deep")).unwrap();
        for (f, t) in [("a-note.md", "a"), ("MEMORY.md", "index"), ("skip.txt", "no")] {
            std::fs::write(mem.join(f), t).unwrap();
        }
        std::fs::write(dir.join("proj-b").join("memory").join("b.md"), "b").unwrap();
        std::fs::write(dir.join("proj-b").join("memory").join("deep").join("c.md"), "c").unwrap();
        let names = |v: Vec<PathBuf>| v.iter().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(names(rule_files(&mem.to_string_lossy())), vec!["proj-a/memory/MEMORY.md", "proj-a/memory/a-note.md"]);
        assert_eq!(
            names(rule_files(&format!("{}/proj-*/memory/*.md", dir.display()))),
            vec!["proj-a/memory/MEMORY.md", "proj-a/memory/a-note.md", "proj-b/memory/b.md"]
        );
        assert_eq!(names(rule_files(&format!("{}/**/c.md", dir.display()))), vec!["proj-b/memory/deep/c.md"]);
        assert_eq!(names(rule_files(&format!("{}/proj-[b]/memory/b.md", dir.display()))), vec!["proj-b/memory/b.md"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn tempfile_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("tb-rules-{}-{}", std::process::id(), rand::random::<u32>()));
        std::fs::create_dir_all(&d).unwrap();
        // Without Windows' `\\?\`, in which `/` isn't a separator: rules are written as plain paths.
        PathBuf::from(std::fs::canonicalize(d).unwrap().to_string_lossy().trim_start_matches(r"\\?\"))
    }
}
