//! What waits for the owner, as a phone lists it (docs/PHONE-API.md, `needs_item`): what Needs you has on
//! the Mac, with the failed tasks, stopped stages and new plans the Mac shows on their own pages.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::app::App;
use crate::phone_push::{ask_key, failed_key, plan_key, stage_key, task_key, BREAK};
use crate::phone_text::{cut, no_commands};
use crate::util::*;
use crate::{ask, board, deliver, design, home, human, p, waves};

const BACKGROUND: usize = 1_000;

/// The items up now, most urgent first, or the ones put off, soonest back first.
pub fn list(app: &App, later: bool) -> Result<Vec<Value>> {
    Ok(read(app, later, None)?.0)
}

/// The text of the item named `key`, all of it.
pub fn whole_text(app: &App, key: &str) -> Result<Option<String>> {
    let up = read(app, false, Some(key))?.1;
    Ok(if up.is_some() { up } else { read(app, true, Some(key))?.1 })
}

fn read(app: &App, later: bool, whole: Option<&str>) -> Result<(Vec<Value>, Option<String>)> {
    let mut all = Needs { app, mac: app.phone_access.mac_id().unwrap_or_default(), out: vec![], whole: (whole, None) };
    let (up, off) = home::needs(app)?;
    let mut asked = HashSet::new();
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

/// The item named `key`, up or put off.
pub fn find(app: &App, key: &str) -> Result<Option<Value>> {
    Ok(all(app)?.into_iter().find(|i| i["key"] == key))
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
        out.push(Stop {
            kind: stop["kind"].as_str().unwrap_or("").to_string(),
            wave,
            next: list.iter().filter_map(|w| w["wave"].as_i64()).find(|n| *n > wave),
            at: stop["at"].as_str().map(str::to_string).unwrap_or_else(finished),
            failed: stop["tasks"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)).collect(),
            goal,
        });
    }
    Ok(out)
}

struct Needs<'a> {
    app: &'a App,
    mac: String,
    out: Vec<Value>,
    /// The item whose text is wanted whole, and that text.
    whole: (Option<&'a str>, Option<String>),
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
    put_off_id: String,
    urgent: bool,
    later: Value,
}

impl Needs<'_> {
    fn add(&mut self, i: Item) {
        let last = if i.later.is_null() { "put_off" } else { "bring_back" };
        let can: Vec<&str> = i.can.iter().copied().chain([last]).collect();
        let later = if i.later.is_null() { Value::Null } else { json!({"until": i.later["until"], "after_goal": i.later["after_goal"]}) };
        let mut row = json!({
            "key": i.key, "kind": i.kind, "at": i.at, "urgent": i.urgent, "project": i.project, "ref": i.about,
            "goal": i.goal.map(|g| json!({"ref": rf("goal", g.id()), "name": g.v("name")})), "wave": i.wave,
            "title": i.title, "background": i.background.map(|b| clip(&no_commands(&b), BACKGROUND)).filter(|b| !b.is_empty()),
            "ask": i.ask, "can": can, "face_id": i.face, "put_off_id": i.put_off_id, "later": later, "cut": [],
        });
        let text = no_commands(&i.text);
        cut(&mut row, "text", &text);
        if row["key"].as_str() == self.whole.0 {
            self.whole.1 = Some(text);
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
        // Options from `tb question` carry neither.
        for q in asks["questions"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
            q.entry("header").or_insert(json!(""));
            q.entry("multi").or_insert(json!(false));
        }
        let picker = asks["picker"] == true;
        let question = t.s("question").filter(|q| !q.trim().is_empty());
        let latest = t.s("latest").filter(|l| !l.trim().is_empty());
        let (kind, can, face, text): (_, &[&str], &[&str], _) = if t.b("lost") {
            ("lost", &["resume"], &["resume"], "Its terminal closed before it finished.".to_string())
        } else if t.s("needs_reason") == Some("start_failed") {
            ("failed", &["try_again"], &["try_again"], question.or(latest).unwrap_or("It couldn't start.").to_string())
        } else if design::waiting(t) {
            ("design", &["approve", "changes"], &[], "The design is ready to look at.".to_string())
        } else if human::is(t) {
            let what = question.or(t.s("detail")).unwrap_or("");
            ("todo", &["done", "not_needed", "waiting"], &[], what.to_string())
        } else if home::agent_waiting(t) {
            // The Mac lists it until its terminal carries on.
            if t.s("answered_at").is_some() || deliver::answer_held(self.app, t.id())? {
                return Ok(());
            }
            let text = question.or(item["text"].as_str().filter(|s| !s.is_empty())).or(latest).unwrap_or("It waits for you.");
            ("question", if picker { &["pick"] } else { &["answer", "answer_later"] }, &[], text.to_string())
        } else {
            // It waits on the network or on Claude, and goes on by itself.
            return Ok(());
        };
        let background = latest.filter(|l| matches!(kind, "question" | "lost") && *l != text).map(str::to_string);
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
            ..Default::default()
        });
        Ok(())
    }

    fn alert(&mut self, item: &Value, task: Option<&Row>, main: Option<i64>) -> Result<()> {
        let id = item["id"].as_str().unwrap_or("");
        let goal_id = item["goal"].as_str().and_then(home::number).or(task.and_then(|t| t.i("goal_id")));
        // A plan that didn't run has an item of its own, which says so.
        if item["key"].as_str().is_some_and(|k| k.starts_with("goal-plan:")) && goal_id.is_some() {
            return Ok(());
        }
        let goal = board::find_goal(self.app, goal_id)?;
        let broken = main.map(|b| self.app.db.q1("SELECT branch, project FROM breaks WHERE id = ?", p![b])).transpose()?.flatten();
        let title = match (&broken, item["title"].as_str(), task, &goal) {
            (Some(b), ..) if b.st("branch") == "main" => "Main is broken".to_string(),
            (Some(b), ..) => format!("{} is broken", b.st("branch")),
            (_, Some(t), ..) => t.to_string(),
            (_, _, Some(t), _) => t.st("title"),
            (.., Some(g)) => g.st("name"),
            _ => "Needs a look".to_string(),
        };
        let project = [broken.as_ref(), task, goal.as_ref()].into_iter().flatten().map(|r| r.v("project")).next();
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
            text: item["text"].as_str().unwrap_or("").to_string(),
            background: item["detail"].as_str().map(str::to_string),
            put_off_id: id.to_string(),
            urgent: item["urgent"] == true,
            later: item["later"].clone(),
            ..Default::default()
        });
        Ok(())
    }

    fn failed(&mut self) -> Result<()> {
        for t in failed_tasks(self.app)? {
            let goal = board::find_goal(self.app, t.i("goal_id"))?;
            let why = t.st("summary");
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
