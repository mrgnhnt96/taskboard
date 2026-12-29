//! What waits for the owner, as a phone lists it (docs/PHONE-API.md, `needs_item`): what Needs you has on
//! the Mac, with the failed tasks, stopped stages and new plans the Mac shows on their own pages.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::app::App;
use crate::phone_push::{ask_key, failed_key, plan_key, stage_key, task_key, BREAK};
use crate::phone_text::{cut, no_commands, told};
use crate::util::*;
use crate::{ask, board, design, dispatch, goal_plans, held, home, human, p, pending_cut, phone_gist, quiet, waves};

/// A to-do's step, or what comes before its steps, that's longer isn't part of a list.
const STEP: usize = 1_000;
/// The most steps, or tasks of a stage, an item lists.
const LISTED: usize = 50;

/// The items up now, most urgent first, or the ones put off, soonest back first.
pub fn list(app: &App, later: bool) -> Result<Vec<Value>> {
    Ok(read(app, if later { Shown::Later } else { Shown::Up }, None)?.0)
}

/// The questions the owner answered for when work hours open, next to go first. Each has the answer in
/// `held`, which can still be changed or taken back.
pub fn held(app: &App) -> Result<Vec<Value>> {
    Ok(read(app, Shown::Held, None)?.0)
}

/// The fields of an item that may be cut.
pub const LONG: &[&str] = &["text", "background", "changes"];

/// The `field` (one of [`LONG`]) of the item named `key`, all of it.
pub fn whole_text(app: &App, key: &str, field: &str) -> Result<Option<String>> {
    for shown in [Shown::Up, Shown::Later, Shown::Held] {
        if let Some(text) = read(app, shown, Some((key, field)))?.1 {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// Which items a list has: the ones up now, the ones put off, or the ones with an answer that waits.
#[derive(Clone, Copy, PartialEq)]
enum Shown {
    Up,
    Later,
    Held,
}

fn read(app: &App, shown: Shown, whole: Option<(&str, &str)>) -> Result<(Vec<Value>, Option<String>)> {
    let later = shown == Shown::Later;
    let mut all = Needs { app, mac: app.phone_access.mac_id().unwrap_or_default(), held: shown == Shown::Held, out: vec![], whole: (whole, None), gists: phone_gist::kept(app)? };
    let (up, off) = home::needs(app)?;
    let mut asked = HashSet::new();
    if shown == Shown::Held {
        for item in up.into_iter().chain(off) {
            all.item(&item, &mut asked)?;
        }
        let mut out = all.out;
        out.sort_by_key(|i| (i["held"]["until"].as_str().unwrap_or("").to_string(), i["key"].as_str().unwrap_or("").to_string()));
        return Ok((out, all.whole.1));
    }
    for item in if later { off } else { up } {
        all.item(&item, &mut asked)?;
    }
    all.failed()?;
    all.stages()?;
    all.plans()?;
    let mut out = all.out;
    out.retain(|i| i["later"].is_null() != later);
    let text = |i: &Value, k: &str| i[k].as_str().unwrap_or("").to_string();
    if later {
        // One with no set time comes last.
        let until = |i: &Value| i["later"]["until"].as_str().unwrap_or("~").to_string();
        out.sort_by_key(|i| (until(i), text(i, "key")));
    } else {
        out.sort_by_key(|i| (i["urgent"] == true, text(i, "at"), text(i, "key")));
        out.reverse();
    }
    Ok((out, all.whole.1))
}

/// Every item, the ones up now first.
pub fn all(app: &App) -> Result<Vec<Value>> {
    let mut out = list(app, false)?;
    out.extend(list(app, true)?);
    Ok(out)
}

/// The item named `key`: up, put off, or with an answer that waits.
pub fn find(app: &App, key: &str) -> Result<Option<Value>> {
    let up = all(app)?.into_iter().find(|i| i["key"] == key);
    Ok(if up.is_some() { up } else { held(app)?.into_iter().find(|i| i["key"] == key) })
}

/// The item about `r` itself, a task or goal, up or put off.
pub fn about(app: &App, r: &str) -> Result<Option<Value>> {
    Ok(all(app)?.into_iter().find(|i| i["ref"] == r && i["kind"] != "alert"))
}

/// Tasks an agent gave up on, until they're tried again or their goal goes on without them. One the owner
/// stopped isn't news to them.
pub fn failed_tasks(app: &App) -> Result<Vec<Row>> {
    let mut rows = app.db.q(
        "SELECT t.*, g.name AS goal_name, g.accepted AS accepted FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id \
         LEFT JOIN goal_waves w ON w.goal_id = t.goal_id AND w.wave = t.wave \
         WHERE t.status = 'done' AND t.failed = 1 AND w.released_at IS NULL \
         AND COALESCE(g.archived, 0) = 0 AND COALESCE(g.paused, 0) = 0 AND COALESCE(g.deprioritized, 0) = 0 \
         AND COALESCE((SELECT e.who FROM events e WHERE e.task_id = t.id AND e.kind = 'status' AND e.text LIKE 'Failed:%' ORDER BY e.id DESC LIMIT 1), '') <> ?",
        p![board::OWNER],
    )?;
    rows.retain(|t| !board::accepted_failed(t).contains(&t.id()));
    Ok(rows)
}

/// Goals Claude planned, from an idea or from words, that nobody has run yet. `n` is how many tasks each
/// has, `plan` the goal plan it came from, and `run_dropped` why it didn't run by itself as asked. One
/// that still will isn't here.
pub fn ready_plans(app: &App) -> Result<Vec<Row>> {
    app.db.q(
        "SELECT g.*, COUNT(t.id) AS n, p.id AS plan, p.run_dropped AS run_dropped FROM goals g JOIN tasks t ON t.goal_id = g.id \
         LEFT JOIN goal_plans p ON p.goal_id = g.id \
         WHERE (p.id IS NOT NULL OR EXISTS (SELECT 1 FROM ideas i WHERE i.goal_id = g.id AND i.state = 'planned')) \
         AND COALESCE(p.run, 0) = 0 AND COALESCE(g.archived, 0) = 0 AND COALESCE(g.paused, 0) = 0 AND COALESCE(g.deprioritized, 0) = 0 \
         AND g.ran_at IS NULL AND COALESCE(g.start_at, '') = '' GROUP BY g.id HAVING SUM(t.status <> 'planned') = 0",
        p![],
    )
}

/// What a stop needs: the goal's name and wave, and when it stopped.
pub struct Stop {
    pub goal: Row,
    pub kind: String,
    pub wave: i64,
    pub next: Option<i64>,
    pub at: String,
    pub failed: Vec<String>,
    /// The tasks of the wave that finished, and the ones the next wave starts.
    pub finished: Vec<String>,
    pub starts: Vec<String>,
    /// How many tasks wait until it goes on.
    pub holds: usize,
}

/// The goals that won't go past a wave until the owner continues them.
pub fn stops(app: &App) -> Result<Vec<Stop>> {
    let goals = app.db.q(
        "SELECT * FROM goals g WHERE COALESCE(archived, 0) = 0 AND COALESCE(paused, 0) = 0 AND COALESCE(deprioritized, 0) = 0 \
         AND (EXISTS (SELECT 1 FROM goal_waves w WHERE w.goal_id = g.id AND (w.stop_after = 1 OR w.held_at IS NOT NULL) AND w.released_at IS NULL) \
              OR EXISTS (SELECT 1 FROM tasks t WHERE t.goal_id = g.id AND t.wave IS NOT NULL AND t.status = 'done' AND t.failed = 1))",
        p![],
    )?;
    let mut out = vec![];
    for goal in goals {
        let tasks = board::goal_tasks(app, goal.id())?;
        if !waves::uses_waves(&tasks) || board::goal_finished(app, goal.id())? {
            continue;
        }
        let list = waves::waves(app, &goal, &tasks)?;
        let Some(stop) = waves::stop(&list) else { continue };
        let wave = stop["wave"].as_i64().unwrap_or(0);
        let finished = || tasks.iter().filter(|t| t.i("wave") == Some(wave)).filter_map(|t| t.s("finished_at")).max().unwrap_or("").to_string();
        let next = list.iter().filter_map(|w| w["wave"].as_i64()).find(|n| *n > wave);
        let titles = |keep: &dyn Fn(&Row) -> bool| tasks.iter().filter(|t| keep(t)).take(LISTED).map(|t| t.st("title")).collect();
        let done = |t: &Row| t.s("status") == Some("done");
        // A held wave is the one that starts.
        let (past, to_come) = match stop["kind"].as_str() {
            Some("held") => (list.iter().filter_map(|w| w["wave"].as_i64()).take_while(|n| *n < wave).last(), Some(wave)),
            _ => (Some(wave), next),
        };
        out.push(Stop {
            finished: titles(&|t| past.is_some() && t.i("wave") == past && done(t) && !t.b("failed")),
            starts: titles(&|t| to_come.is_some() && t.i("wave") == to_come && !done(t)),
            holds: tasks.iter().filter(|t| t.s("status") == Some("queued")).count(),
            kind: stop["kind"].as_str().unwrap_or("").to_string(),
            wave,
            next,
            at: stop["at"].as_str().map(str::to_string).unwrap_or_else(finished),
            failed: stop["tasks"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)).collect(),
            goal,
        });
    }
    Ok(out)
}

/// What a design changes, as its designer put it: handing it in, or attaching it.
fn changes(app: &App, t: &Row) -> Result<Option<String>> {
    if let Some(said) = design::approval(t)["body"]["summary"].as_str().filter(|s| !s.trim().is_empty()) {
        return Ok(Some(said.to_string()));
    }
    let row = app.db.q1(
        "SELECT summary FROM attachments WHERE task_id = ? AND kind = 'design' AND removed_at IS NULL AND TRIM(COALESCE(summary, '')) <> '' ORDER BY id DESC",
        p![t.id()],
    )?;
    Ok(row.map(|a| a.st("summary")))
}

/// What a line of a list says after its number or bullet.
fn listed(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = match digits {
        0 => line.strip_prefix(['-', '*', '•'])?,
        1..=2 => line[digits..].strip_prefix(['.', ')'])?,
        _ => return None,
    };
    rest.strip_prefix(' ').map(str::trim).filter(|s| !s.is_empty())
}

/// A to-do's steps, and what's said before them. What follows the list is its last step, and a list
/// inside a step stays in it. No steps when it isn't written as a list, or it's too long to be one.
fn steps(detail: &str) -> (Vec<String>, Option<String>) {
    let (mut before, mut steps, mut indent, mut after) = (vec![], Vec::<String>::new(), 0, false);
    for line in detail.lines() {
        let deep = line.len() - line.trim_start().len();
        match listed(line) {
            Some(step) if steps.is_empty() || deep <= indent => {
                indent = deep;
                steps.push(step.to_string());
            }
            _ if steps.is_empty() => before.push(line),
            _ if line.trim().is_empty() => {
                after = true;
                continue;
            }
            _ if after && deep <= indent => steps.push(line.trim().to_string()),
            _ => {
                let step = steps.last_mut().expect("a step is there");
                step.push('\n');
                step.push_str(line.trim());
            }
        }
        after = false;
    }
    let before = before.join("\n").trim().to_string();
    if steps.is_empty() || steps.len() > LISTED || steps.iter().any(|s| s.chars().count() > STEP) || before.chars().count() > STEP {
        return (vec![], None);
    }
    (steps, Some(before).filter(|b| !b.is_empty()))
}

/// What a task last said in full, when `latest` is only the start of it: a card on the Mac has room for a
/// line, and its log has the rest.
fn unshortened(app: &App, t: &Row, latest: &str) -> Result<String> {
    let Some(start) = latest.strip_suffix('…') else { return Ok(latest.to_string()) };
    let events = app.db.q("SELECT kind, text, data FROM events WHERE task_id = ? ORDER BY id DESC LIMIT 100", p![t.id()])?;
    let whole = events.iter().find_map(|e| {
        let data: Value = e.s("data").and_then(|d| serde_json::from_str(d).ok()).unwrap_or_default();
        let full = match e.s("kind") {
            Some("checkpoint") => {
                let sentence = |v: &Value| v.as_str().map(|s| format!("{}.", s.trim().trim_end_matches('.')));
                let done = data["done"].as_array().and_then(|d| d.last()).and_then(sentence);
                let next = data["next"].as_array().and_then(|n| n.first()).and_then(sentence).map(|n| format!("Next: {n}"));
                done.into_iter().chain(next).collect::<Vec<_>>().join("\n\n")
            }
            _ => data["said"].as_str().map_or_else(|| e.st("text"), str::to_string),
        };
        one_line(&full, usize::MAX).starts_with(start).then_some(full)
    });
    Ok(whole.unwrap_or_else(|| latest.to_string()))
}

struct Needs<'a> {
    app: &'a App,
    mac: String,
    /// Only the questions with an answer that waits are wanted.
    held: bool,
    out: Vec<Value>,
    /// The item and its field wanted whole, and that text.
    whole: (Option<(&'a str, &'a str)>, Option<String>),
    /// What long backgrounds come down to.
    gists: Value,
}

/// What differs between items; the rest follows from it.
#[derive(Default)]
struct Item<'a> {
    key: String,
    kind: &'a str,
    at: String,
    project: Value,
    about: Value,
    goal: Option<&'a Row>,
    wave: Value,
    title: String,
    text: String,
    background: Option<String>,
    ask: Value,
    can: &'a [&'a str],
    face: &'a [&'a str],
    /// The owner's answer that waits for work hours.
    answer: Option<Value>,
    /// The goal plan that failed.
    plan: Option<i64>,
    /// The release whose cut was dropped.
    release: Option<String>,
    /// The backlog item that holds a PR until the owner approves or rejects it.
    issue: Option<String>,
    put_off_id: String,
    urgent: bool,
    later: Value,
    holds: usize,
    changes: Option<String>,
    steps: Vec<String>,
    finished: Vec<String>,
    next: Vec<String>,
    waiting: Vec<String>,
}

/// How many tasks an item on the Mac's own list holds up.
fn holds(item: &Value) -> usize {
    item["holds"]["tasks"].as_array().map_or(0, Vec::len)
}

/// The names of the first tasks in `refs`.
fn titles<'a>(app: &App, refs: impl IntoIterator<Item = &'a str>) -> Result<Vec<String>> {
    let tasks = refs.into_iter().take(LISTED).map(|r| board::find_task(app, home::number(r)));
    Ok(tasks.collect::<Result<Vec<_>>>()?.iter().flatten().map(|t| t.st("title")).collect())
}

impl Needs<'_> {
    fn add(&mut self, i: Item) {
        let last = if i.later.is_null() { "put_off" } else { "bring_back" };
        let can: Vec<&str> = i.can.iter().copied().chain([last]).collect();
        let later = if i.later.is_null() { Value::Null } else { json!({"until": i.later["until"], "after_goal": i.later["after_goal"], "back": i.later["back"] == true}) };
        let list = |texts: Vec<String>| texts.iter().map(|t| no_commands(t)).collect::<Vec<_>>();
        let more = |text: Option<String>| text.map(|t| no_commands(&t)).filter(|t| !t.trim().is_empty());
        let (background, changes) = (more(i.background), more(i.changes));
        let gist = background.as_deref().map(|b| phone_gist::of(&self.gists, b)).unwrap_or_default();
        let mut row = json!({
            "key": i.key, "kind": i.kind, "at": i.at, "urgent": i.urgent, "project": i.project, "ref": i.about,
            "goal": i.goal.map(|g| json!({"ref": rf("goal", g.id()), "name": g.v("name")})), "wave": i.wave, "plan": i.plan, "release": i.release, "issue": i.issue,
            "title": i.title, "background": null, "gist": gist,
            "holds": i.holds, "changes": null, "steps": list(i.steps), "finished": list(i.finished), "next": list(i.next), "waiting": list(i.waiting),
            "ask": i.ask, "can": can, "face_id": i.face, "put_off_id": i.put_off_id, "later": later, "held": i.answer, "cut": [],
        });
        let text = told(&i.text);
        for (field, text) in LONG.iter().zip([Some(text), background, changes]) {
            let Some(text) = text else { continue };
            cut(&mut row, field, &text);
            if self.whole.0.is_some_and(|w| row["key"].as_str() == Some(w.0) && *field == w.1) {
                self.whole.1 = Some(text);
            }
        }
        self.out.push(row);
    }

    /// Something on the Mac's own list.
    fn item(&mut self, item: &Value, asked: &mut HashSet<i64>) -> Result<()> {
        let id = item["id"].as_str().unwrap_or("");
        if id.is_empty() || item["stage"] == true || id.starts_with("stopped:") {
            return Ok(());
        }
        let task = board::find_task(self.app, item["task"].as_str().and_then(home::number))?;
        let waits = task.as_ref().is_some_and(|t| t.s("status") == Some("needs"));
        let main = item["key"].as_str().and_then(|k| k.strip_prefix(BREAK)).and_then(|n| n.parse::<i64>().ok());
        if !waits || main.is_some() {
            self.alert(item, task.as_ref(), main)?;
        }
        match task.filter(|t| waits && !home::quietly_stopped(&item["card"]) && asked.insert(t.id())) {
            Some(t) => self.task(item, &t, main.is_some()),
            None => Ok(()),
        }
    }

    /// A task that asks something. Under a broken main (`own`) it's an item apart, with a put-off of its own.
    fn task(&mut self, item: &Value, t: &Row, own: bool) -> Result<()> {
        let goal = board::find_goal(self.app, t.i("goal_id"))?;
        let mut asks = ask::card(t);
        // Options from `tb question` carry neither. `asks["questions"]` would turn a null ask into an object.
        for q in asks.get_mut("questions").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            q.entry("header").or_insert(json!(""));
            q.entry("multi").or_insert(json!(false));
        }
        let picker = asks["picker"] == true;
        let question = t.s("question").filter(|q| !q.trim().is_empty());
        let latest = t.s("latest").filter(|l| !l.trim().is_empty());
        let mut answer = None;
        let (kind, can, face, text): (_, &[&str], &[&str], _) = if t.b("lost") {
            ("lost", &["resume"], &["resume"], "Its terminal closed before it finished.".to_string())
        } else if t.s("needs_reason") == Some("start_failed") {
            ("failed", &["try_again"], &["try_again"], question.or(latest).unwrap_or("It couldn't start.").to_string())
        } else if design::waiting(t) {
            ("design", &["approve", "changes"], &[], "The design is ready to look at.".to_string())
        } else if human::is(t) {
            let what = question.or(t.s("detail")).unwrap_or("");
            ("todo", &["done", "not_needed", "cant_do", "waiting"], &[], what.to_string())
        } else if home::agent_waiting(t) {
            // The Mac lists it until its terminal carries on.
            if t.s("answered_at").is_some() {
                return Ok(());
            }
            answer = held::of(self.app, t)?;
            if answer.is_some() != self.held || answer.as_ref().is_some_and(|j| !held::waits(j)) {
                return Ok(());
            }
            let text = question.or(item["text"].as_str().filter(|s| !s.is_empty())).or(latest).unwrap_or("It waits for you.");
            let can: &[&str] = match (picker, self.held) {
                (true, false) => &["pick", "pick_words", "pick_later"],
                (true, true) => &["pick", "pick_words", "pick_later", "take_back"],
                (false, false) => &["answer", "answer_later"],
                (false, true) => &["answer", "answer_later", "take_back"],
            };
            ("question", can, &[], text.to_string())
        } else {
            // It waits on the network or on Claude, and goes on by itself.
            return Ok(());
        };
        if self.held && answer.is_none() {
            return Ok(());
        }
        let (steps, before) = if kind == "todo" { steps(&t.st("detail")) } else { (vec![], None) };
        let background = match latest.filter(|l| matches!(kind, "question" | "lost") && *l != text) {
            Some(l) => Some(unshortened(self.app, t, l)?),
            None => before,
        };
        let waiting = match kind {
            "failed" => titles(self.app, item["holds"]["tasks"].as_array().into_iter().flatten().filter_map(Value::as_str))?,
            _ => vec![],
        };
        self.add(Item {
            key: task_key(self.app, &self.mac, t)?,
            kind,
            at: item["at"].as_str().unwrap_or("").to_string(),
            project: t.v("project"),
            about: json!(human::task_ref(t)),
            goal: goal.as_ref(),
            title: t.st("title"),
            text,
            background,
            ask: if kind == "question" { asks } else { Value::Null },
            can,
            face,
            put_off_id: if own { format!("{}{}", home::TASK_ID, human::task_ref(t)) } else { item["id"].as_str().unwrap_or("").to_string() },
            urgent: item["urgent"] == true && !own,
            later: item["later"].clone(),
            holds: holds(item),
            changes: if kind == "design" { changes(self.app, t)? } else { None },
            answer: answer.as_ref().map(|j| held::shown(self.app, j)).transpose()?,
            steps,
            waiting,
            ..Default::default()
        });
        Ok(())
    }

    fn alert(&mut self, item: &Value, task: Option<&Row>, main: Option<i64>) -> Result<()> {
        let id = item["id"].as_str().unwrap_or("");
        if self.held {
            return Ok(());
        }
        let goal_id = item["goal"].as_str().and_then(home::number).or(task.and_then(|t| t.i("goal_id")));
        let plan = item["key"].as_str().map(|k| goal_plans::of_alert(self.app, k)).transpose()?.flatten();
        // A plan that didn't run has an item of its own, which says so. One that didn't fail after all has
        // nothing to look at.
        if plan.as_ref().is_some_and(|p| goal_id.is_some() || (p.s("state") != Some("failed") && task.is_none())) {
            return Ok(());
        }
        let goal = board::find_goal(self.app, goal_id)?;
        let broken = main.map(|b| self.app.db.q1("SELECT branch, project FROM breaks WHERE id = ?", p![b])).transpose()?.flatten();
        let cut = item["key"].as_str().map(|k| pending_cut::of_alert(self.app, k)).transpose()?.flatten();
        let cut_name = cut.as_ref().and_then(|c| c["name"].as_str()).map(str::to_string);
        let issue = item["issue"].as_str().filter(|_| dispatch::asks_owner(item)).map(str::to_string);
        // The Mac keeps a weekly review until it's opened, which a phone can't do.
        let dismisses = !home::not_an_alert(id) && (!dispatch::stays(item) || dispatch::quiet(item));
        let can: &[&str] = match (&issue, dismisses) {
            (Some(_), _) => &["approve_fix", "reject_fix"],
            (_, true) => &["dismiss"],
            _ => &[],
        };
        let title = match (&broken, item["title"].as_str(), task, &goal) {
            _ if cut_name.is_some() => format!("{} wasn't released", cut_name.as_deref().unwrap_or("")),
            (Some(b), ..) if b.st("branch") == "main" => "Main is broken".to_string(),
            (Some(b), ..) => format!("{} is broken", b.st("branch")),
            (_, Some(t), ..) => t.to_string(),
            (_, _, Some(t), _) => t.st("title"),
            (.., Some(g)) => g.st("name"),
            _ => "Needs a look".to_string(),
        };
        // Work gone quiet says it all in its detail; its text is that after the title, for a notification.
        let detail = item["detail"].as_str().map(str::to_string);
        let (text, background) = match detail {
            Some(d) if item["key"].as_str().is_some_and(quiet::is_key) => (format!("{d}."), None),
            _ if cut.is_some() => (format!("Its cut was dropped: {}.", cut.as_ref().and_then(|c| c["why"].as_str()).unwrap_or("").trim_end_matches('.')), None),
            d => (item["text"].as_str().unwrap_or("").to_string(), d),
        };
        let project = [broken.as_ref(), task, goal.as_ref(), plan.as_ref()].into_iter().flatten().map(|r| r.v("project")).next();
        let project = project.or_else(|| cut.as_ref().map(|c| c["project"].clone()));
        self.add(Item {
            key: match main {
                Some(b) => ask_key(&self.mac, &["break", &b.to_string()]),
                None => ask_key(&self.mac, &["urgent", id]),
            },
            kind: "alert",
            at: item["at"].as_str().unwrap_or("").to_string(),
            project: project.unwrap_or(Value::Null),
            about: match (main, task, &goal) {
                (Some(_), ..) => Value::Null,
                (_, Some(t), _) => json!(human::task_ref(t)),
                (_, _, Some(g)) => json!(rf("goal", g.id())),
                _ => Value::Null,
            },
            goal: goal.as_ref(),
            title,
            text,
            background,
            can,
            plan: plan.as_ref().map(Row::id),
            release: cut_name,
            issue,
            put_off_id: id.to_string(),
            urgent: item["urgent"] == true,
            later: item["later"].clone(),
            holds: holds(item),
            ..Default::default()
        });
        Ok(())
    }

    fn failed(&mut self) -> Result<()> {
        for t in failed_tasks(self.app)? {
            let goal = board::find_goal(self.app, t.i("goal_id"))?;
            let why = t.st("summary");
            let holds = home::failed_holds(self.app, &t)?;
            // The number alone: an H task's put-off is kept with the rest.
            let put_off_id = format!("{}T{}", home::TASK_ID, t.id());
            self.add(Item {
                key: failed_key(&self.mac, &t),
                kind: "failed",
                at: t.st("finished_at"),
                project: t.v("project"),
                about: json!(human::task_ref(&t)),
                goal: goal.as_ref(),
                title: t.st("title"),
                text: if why.trim().is_empty() { "It failed.".to_string() } else { format!("It failed: {}", why.trim()) },
                can: &["try_again"],
                face: &["try_again"],
                holds: holds.len(),
                waiting: titles(self.app, holds.iter().map(String::as_str))?,
                later: home::put_off_until(self.app, &put_off_id).unwrap_or(Value::Null),
                put_off_id,
                ..Default::default()
            });
        }
        Ok(())
    }

    fn stages(&mut self) -> Result<()> {
        for s in stops(self.app)? {
            let (n, id) = (s.wave, home::stage_id(s.goal.id(), s.wave));
            let text = match (s.kind.as_str(), s.next) {
                ("review", Some(next)) => format!("Stage {n} is done. Look it over before stage {next} starts."),
                ("review", None) => format!("Stage {n} is done. Look it over."),
                ("held", _) => format!("Stage {n} is held. It starts when you continue."),
                _ => format!("Stage {n} finished, but {} failed. Try again, or go on without it.", s.failed.join(", ")),
            };
            self.add(Item {
                key: stage_key(&self.mac, s.goal.id(), n, &s.at),
                kind: "stage",
                at: s.at,
                project: s.goal.v("project"),
                about: json!(rf("goal", s.goal.id())),
                goal: Some(&s.goal),
                wave: json!(n),
                title: s.goal.st("name"),
                text,
                can: &["continue"],
                face: if s.kind == "review" { &[] } else { &["continue"] },
                later: home::put_off_until(self.app, &id).unwrap_or(Value::Null),
                put_off_id: id,
                holds: s.holds,
                finished: s.finished,
                next: s.starts,
                ..Default::default()
            });
        }
        Ok(())
    }

    fn plans(&mut self) -> Result<()> {
        for g in ready_plans(self.app)? {
            let id = format!("{}{}", home::PLAN_ID, g.id());
            let tasks = match g.i0("n") {
                1 => "1 task".to_string(),
                n => format!("{n} tasks"),
            };
            self.add(Item {
                key: plan_key(&self.mac, &g),
                kind: "plan",
                at: g.st("created_at"),
                project: g.v("project"),
                about: json!(rf("goal", g.id())),
                goal: Some(&g),
                title: g.st("name"),
                text: match g.s("run_dropped") {
                    Some(why) => format!("The plan is ready: {tasks}. It didn't run. {why}"),
                    None => format!("The plan is ready: {tasks}."),
                },
                can: &["run"],
                face: &["run"],
                later: home::put_off_until(self.app, &id).unwrap_or(Value::Null),
                put_off_id: id,
                ..Default::default()
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_todo_written_as_a_list_has_steps() {
        let (list, before) = steps("Only the account owner can make this key.\n\n1. Open Users and Access.\n2) Make a key:\n   - name it Build\n   - download it\n\n3. Copy the file.\nIt downloads once.\n\nSend back the key's ID.");
        assert_eq!(list, ["Open Users and Access.", "Make a key:\n- name it Build\n- download it", "Copy the file.\nIt downloads once.", "Send back the key's ID."]);
        assert_eq!(before.as_deref(), Some("Only the account owner can make this key."));
    }

    #[test]
    fn a_todo_in_plain_words_has_none() {
        for plain in ["", "Ask Sam for the file.", "It costs\n2026. a year", "-5 degrees", "1.5 GB is enough"] {
            assert_eq!(steps(plain), (vec![], None), "{plain}");
        }
    }
}
