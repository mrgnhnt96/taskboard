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

fn verdict_schema(reply: bool) -> Value {
    let verdicts = if reply { json!(["answered", "ask", "none"]) } else { json!(["answered", "ask"]) };
    json!({"type": "object", "required": ["verdict"], "properties": {
        "verdict": {"enum": verdicts}, "answer": {"type": "string"},
        "source": {"type": "string"}, "question": {"type": "string"}}})
}

/// How much of the owner's rules the screener reads, all files together, and how many files.
const RULES_BUDGET: usize = 60_000;
const RULES_FILES: usize = 200;

fn has_wildcard(s: &str) -> bool {
    s.contains(['*', '?', '['])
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
    let parts: Vec<String> = pattern.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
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
    let (start, rest) = match parts.split_first() {
        Some((r, rest)) if r == "/" => (PathBuf::from("/"), rest),
        _ => (PathBuf::from("."), &parts[..]),
    };
    walk(start, rest, &mut found);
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
         others share when the task didn't ask for it), or the choices are close and you can't tell. Rewrite the \
         question for {owner} in plain words: say what it's about, explain every reference and term, and keep it \
         short.\nNever invent a rule."
    )];
    if reply {
        parts.push(format!(
            "This is the end of the agent's reply, not a question it filed. When it asks {owner} nothing (it says \
             nothing needs {owner}, only reports what happened, or says what it will do next), answer none."
        ));
    }
    parts.push(format!("The question:\n{question}"));
    if let Some(t) = t {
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
    let low = ask.to_lowercase();
    if FOLDER_TRUST.is_match(ask) {
        return Some("It asks whether to trust a folder, which is always the owner's call.");
    }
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

fn permission_prompt_text(app: &App, t: Option<&Row>, dialog: &str) -> Result<String> {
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
         why: one short line {owner} reads on the task's card, saying what the action does and why it's safe or \
         theirs. Never invent a rule."
    )];
    parts.push(format!("The permission prompt, as the terminal shows it:\n{}", clip(dialog, 4000)));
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
pub fn permission_prompt(app: &App, t: Option<&Row>, ask: &str, dialog: &str) -> Option<Value> {
    if let Some(why) = owners_prompt(ask) {
        return Some(json!({"verdict": "leave", "why": why, "source": "the safety rules"}));
    }
    if !app.cfg.questions.screen {
        return None;
    }
    let p = permission_prompt_text(app, t, dialog).ok()?;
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

/// The prompts the owner typed in terminal `sid` lately, newest last: a human task they asked for there
/// is theirs to do whatever it is.
fn owner_prompts(app: &App, sid: Option<&str>) -> Vec<String> {
    let Some(sid) = sid else { return vec![] };
    let rows = app
        .db
        .q(
            "SELECT COALESCE(full, text) AS prompt FROM session_events WHERE session_id = ? AND kind = 'prompt' AND COALESCE(data, '') != ? ORDER BY id DESC LIMIT 6",
            crate::p![sid, crate::startword::BOARD_PROMPT],
        )
        .unwrap_or_default();
    rows.iter().rev().map(|r| format!("- {}", clip(&one_line(&r.st("prompt"), 1500), 1500))).collect()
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
    let prompts = owner_prompts(app, sid);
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
        let names = |v: Vec<PathBuf>| v.iter().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().to_string()).collect::<Vec<_>>();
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
        std::fs::canonicalize(d).unwrap()
    }
}
