//! What a push says (docs/PHONE-API.md, "Push notifications"): one alert's words, its category and
//! buttons, and the payload Apple gets, cut to fit. When each is sent is `phone_push`'s.
//!
//! The words go through Apple's servers, so code, file paths and links are taken out of them (`plain`).

use once_cell::sync::Lazy;
use regex::{Captures, Regex};
use serde_json::{json, Value};

/// The most Apple takes in one push, in bytes.
pub const MOST: usize = 4096;
/// The options' share of that, as JSON has them: more than this and the question opens in the app.
const OPTIONS_MOST: usize = 2000;
/// A project's or a goal's name in it, so the rest always has room.
const LINE_MOST: usize = 160;

/// The five kinds a phone turns on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Question,
    Approve,
    Broken,
    Idle,
    Finished,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Question, Kind::Approve, Kind::Broken, Kind::Idle, Kind::Finished];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Question => "question",
            Kind::Approve => "approve",
            Kind::Broken => "broken",
            Kind::Idle => "idle",
            Kind::Finished => "finished",
        }
    }
}

/// One alert, the same for every phone.
#[derive(Debug, Clone)]
pub struct Alert {
    pub kind: Kind,
    pub what: &'static str,
    pub key: String,
    pub re: Option<String>,
    pub goal: Option<String>,
    /// What kind it is, as the app names it.
    title: &'static str,
    /// The project's name, None for one that isn't about a project.
    project: Option<String>,
    body: String,
    /// The numbered options, after `body` and never cut.
    tail: String,
    category: String,
    /// What `tb` has besides the usual.
    more: Vec<(&'static str, Value)>,
}

/// What an alert is about.
#[derive(Debug, Clone, Default)]
pub struct About<'a> {
    /// The Mac's name.
    pub mac: &'a str,
    pub key: String,
    pub re: Option<String>,
    pub goal: Option<String>,
    pub goal_name: Option<&'a str>,
    pub project: Option<&'a str>,
}

impl About<'_> {
    /// `body` says what it's about. The project is the subtitle, so `body` leaves it out.
    fn alert(self, kind: Kind, what: &'static str, title: &'static str, body: String) -> Alert {
        let project = self.project.map(|p| clip(&plain(p), LINE_MOST)).filter(|p| !p.is_empty());
        Alert {
            kind,
            what,
            title,
            project,
            body,
            tail: String::new(),
            category: format!("tb.{}", kind.as_str()),
            more: vec![],
            key: self.key,
            re: self.re,
            goal: self.goal,
        }
    }

    /// An agent asks something. `ask` is the task's (`ask::card`), `text` its question in one line.
    pub fn question(self, text: &str, ask: &Value) -> Alert {
        let asked = Asked::read(text, ask);
        let mut a = self.alert(Kind::Question, "question", "Question", asked.body);
        a.category = asked.category;
        a.tail.extend(asked.labels.iter().enumerate().map(|(i, l)| format!("\n{}. {l}", i + 1)));
        a.more = vec![("ask", json!({"picker": asked.picker, "options": asked.labels}))];
        a
    }

    pub fn design(self, task: &str) -> Alert {
        self.alert(Kind::Approve, "design", "Design ready", plain(task))
    }

    pub fn todo(self, task: &str) -> Alert {
        self.alert(Kind::Approve, "todo", "To-do", plain(task))
    }

    pub fn stage(self, done: i64, next: i64) -> Alert {
        let body = self.of_goal(&format!("Stage {done} is done. Stage {next} waits for you."));
        self.alert(Kind::Approve, "stage", "Review stop", body)
    }

    /// A goal Claude planned. `plan` is the goal plan it came from, None for an idea.
    pub fn plan_ready(self, plan: Option<i64>, tasks: i64) -> Alert {
        let body = self.of_goal(&format!("{tasks} task{}, ready to run.", if tasks == 1 { "" } else { "s" }));
        self.alert(Kind::Approve, "plan", "Plan ready", body).plan(plan)
    }

    /// One task Claude planned from the owner's words.
    pub fn task_planned(self, plan: i64, task: &str) -> Alert {
        self.alert(Kind::Approve, "plan", "Plan ready", plain(task)).plan(Some(plan))
    }

    /// A task was planned but didn't start as asked.
    pub fn task_not_started(self, plan: i64, task: &str, why: &str) -> Alert {
        self.alert(Kind::Broken, "plan", "Task didn't start", with_why(task, why)).plan(Some(plan))
    }

    /// Planning failed: `words` are what the owner asked for.
    pub fn plan_failed(self, plan: i64, words: &str) -> Alert {
        self.alert(Kind::Broken, "plan", "Planning failed", plain(words)).plan(Some(plan))
    }

    /// A goal was planned but didn't run as asked.
    pub fn plan_dropped(self, plan: i64, why: &str) -> Alert {
        let body = with_why(self.goal_name.unwrap_or("A goal"), why);
        self.alert(Kind::Broken, "plan", "Goal didn't start", body).plan(Some(plan))
    }

    pub fn task_failed(self, task: &str, why: &str) -> Alert {
        self.alert(Kind::Broken, "task", "Task failed", with_why(task, why))
    }

    pub fn terminal_closed(self, task: &str) -> Alert {
        self.alert(Kind::Broken, "terminal", "Terminal closed", plain(task))
    }

    pub fn release_failed(self, name: &str, why: &str) -> Alert {
        self.alert(Kind::Broken, "release", "Release failed", with_why(name, why))
    }

    pub fn main_broken(self, what: &str) -> Alert {
        self.alert(Kind::Broken, "urgent", "Main is broken", plain(what))
    }

    pub fn urgent(self, what: &str) -> Alert {
        self.alert(Kind::Broken, "urgent", "Urgent", plain(what))
    }

    pub fn idle(self, ready: i64) -> Alert {
        let body = if ready == 1 { format!("1 goal is ready on {}", self.mac) } else { format!("{ready} goals are ready on {}", self.mac) };
        self.alert(Kind::Idle, "idle", "Nothing is running", body)
    }

    pub fn finished(self, result: &str) -> Alert {
        let body = self.of_goal(&plain(result));
        self.alert(Kind::Finished, "goal", "Goal finished", body)
    }

    /// The goal's name, then what's said of it.
    fn of_goal(&self, said: &str) -> String {
        let name = clip(&plain(self.goal_name.unwrap_or("A goal")), LINE_MOST);
        if said.is_empty() {
            return name;
        }
        let stop = if name.ends_with(['.', '!', '?', '…']) { "" } else { "." };
        format!("{name}{stop} {said}")
    }
}

fn with_why(what: &str, why: &str) -> String {
    let (what, why) = (plain(what), plain(why));
    if why.is_empty() {
        what
    } else {
        format!("{what}: {why}")
    }
}

impl Alert {
    fn plan(mut self, id: Option<i64>) -> Alert {
        self.more.push(("plan", json!(id)));
        self
    }

    /// What it says: an alert whose words changed is sent again. When this puts the same alert another
    /// way than the last release did, raise `phone_push::WORDING`.
    pub fn says(&self) -> String {
        json!([self.title, self.project, self.body, self.tail, self.category]).to_string()
    }

    /// The payload for Apple, `MOST` bytes at most: `body`'s text is cut until it fits, never the project or the options.
    pub fn payload(&self, mac: &str) -> Value {
        let mut body = self.body.clone();
        loop {
            let p = self.with_body(mac, &body);
            let over = p.to_string().len().saturating_sub(MOST);
            if over == 0 || body.is_empty() {
                return p;
            }
            // A character is up to 4 bytes and an escaped one up to 6, so this may take a few rounds.
            let keep = body.chars().count().saturating_sub((over / 6).max(2));
            body = clip(&body, keep);
        }
    }

    fn with_body(&self, mac: &str, body: &str) -> Value {
        let mut alert = json!({"title": self.title, "body": format!("{body}{}", self.tail)});
        if let Some(project) = &self.project {
            alert["subtitle"] = json!(project);
        }
        let thread = self.goal.as_ref().or(self.re.as_ref()).map(|r| format!("{mac}.{r}")).unwrap_or_else(|| mac.to_string());
        let mut aps = json!({"alert": alert, "category": self.category, "thread-id": thread, "mutable-content": 1});
        if self.kind != Kind::Finished {
            aps["sound"] = json!("default");
        }
        let mut tb = json!({"v": 1, "mac": mac, "kind": self.kind.as_str(), "what": self.what, "key": self.key, "ref": self.re, "goal": self.goal, "project": self.project});
        for (k, v) in &self.more {
            tb[*k] = v.clone();
        }
        json!({"aps": aps, "tb": tb})
    }
}

/// The background push that takes alerts back.
pub fn withdrawal(mac: &str, keys: &[String]) -> Value {
    json!({"aps": {"content-available": 1}, "tb": {"v": 1, "mac": mac, "withdraw": keys}})
}

/// A question as a notification puts it: what can be answered from its buttons, and what opens the app.
struct Asked {
    body: String,
    category: String,
    picker: bool,
    labels: Vec<String>,
}

impl Asked {
    fn read(text: &str, ask: &Value) -> Asked {
        let none = vec![];
        let questions = ask["questions"].as_array().unwrap_or(&none);
        let picker = ask["picker"] == true;
        let first = questions.first().unwrap_or(&Value::Null);
        let asked = match plain(first["question"].as_str().filter(|q| !q.trim().is_empty()).unwrap_or(text)) {
            q if q.is_empty() => "It's waiting for you.".to_string(),
            q => q,
        };
        let options: Vec<&str> = first["options"].as_array().unwrap_or(&none).iter().filter_map(|o| o["label"].as_str()).collect();
        let open = |more: String| Asked { body: format!("{asked}{more}"), category: "tb.question.open".into(), picker, labels: vec![] };
        if questions.len() > 1 {
            let n = questions.len() - 1;
            return open(format!(" And {n} more question{}.", if n == 1 { "" } else { "s" }));
        }
        if options.is_empty() {
            // A picker takes only what it lists, so with nothing listed there's nothing to reply.
            return if picker { open(String::new()) } else { Asked { body: asked, category: "tb.question".into(), picker, labels: vec![] } };
        }
        // An option is sent back word for word, so one that can't be shown as it is opens in the app.
        let as_is = options.iter().all(|o| plain(o) == **o) && options.iter().map(|o| json!(o).to_string().len()).sum::<usize>() <= OPTIONS_MOST / 2;
        if options.len() > 3 || first["multi"] == true || !as_is {
            return open(format!(" Choose from {}.", options.len()));
        }
        let kind = if picker { "tb.pick" } else { "tb.question" };
        Asked { body: asked, category: format!("{kind}.{}", options.len()), picker, labels: options.iter().map(|o| o.to_string()).collect() }
    }
}

/// `s` in `most` characters, the last an ellipsis when it was cut.
fn clip(s: &str, most: usize) -> String {
    if s.chars().count() <= most {
        return s.to_string();
    }
    let kept: String = s.chars().take(most.saturating_sub(1)).collect();
    if most == 0 {
        String::new()
    } else {
        format!("{}…", kept.trim_end())
    }
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("a fixed pattern")
}

static FENCED: Lazy<Regex> = Lazy::new(|| re(r"(?s)```.*?(?:```|$)"));
static INLINE: Lazy<Regex> = Lazy::new(|| re(r"`([^`\n]*)`"));
static WORDS: Lazy<Regex> = Lazy::new(|| re(r"^[A-Za-z]?[a-z]*(?:[ -][A-Za-z]?[a-z]*)*$"));
static LINK: Lazy<Regex> = Lazy::new(|| re(r"\b[a-z][a-z0-9+.-]*://[^\s)>\]]+"));
/// From a root (`/`, `~/`, `./`), with two slashes or more, or one after a folder code is kept in or
/// before a file's ending.
static PATH: Lazy<Regex> = Lazy::new(|| {
    re(concat!(
        r"(?P<before>^|[\s(\[\x22'“‘=:,])(?:",
        r"(?:~|\.{1,2})?/[\w.@~+-]+(?:/[\w.@+-]*)*",
        r"|[\w.@+-]+(?:/[\w.@+-]+){2,}/?",
        r"|(?:src|lib|libs|docs?|crates|tests?|app|apps|bin|packages|scripts|assets|config|build|target|ios|macos|android|tool|tools)/[\w.@+-]*",
        r"|[\w.@+-]+/[\w@+-]*\.[A-Za-z]\w{0,9}",
        r")"
    ))
});
static FILE: Lazy<Regex> = Lazy::new(|| {
    re(r"\b[\w-]+(?:\.[\w-]+)*\.(?:rs|ts|tsx|jsx|mjs|dart|py|rb|go|swift|kt|java|c|h|cpp|cs|sh|zsh|sql|db|json|jsonl|ya?ml|toml|lock|md|html|css|scss|xml|plist|p8|p12|pem|env|log|txt|csv|gradle|xcodeproj|entitlements)\b")
});
static CODE: Lazy<Regex> = Lazy::new(|| re(r"\b\w+(?:::\w+)+(?:\(\))?|\b\w+(?:\.\w+)*\(\)|\b[A-Za-z0-9]+(?:_[A-Za-z0-9]+)+\b"));
static GAPS: Lazy<Regex> = Lazy::new(|| re(r"\s+"));

/// Text without its code, file paths and links, on one line.
pub fn plain(text: &str) -> String {
    let t = FENCED.replace_all(text, " ");
    let t = LINK.replace_all(&t, "a link");
    let t = INLINE.replace_all(&t, |c: &Captures| if WORDS.is_match(&c[1]) { c[1].to_string() } else { "…".into() });
    let t = PATH.replace_all(&t, "$before…");
    let t = FILE.replace_all(&t, "…");
    let t = CODE.replace_all(&t, "…");
    GAPS.replace_all(&t.replace("**", ""), " ").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: &str = "mac_5dQ0hZ7rTqWc";

    fn fixtures() -> Vec<Value> {
        serde_json::from_str(include_str!("../../../docs/phone-api/pushes.json")).unwrap()
    }

    fn ask(picker: bool, q: &str, options: &[&str]) -> Value {
        let options: Vec<Value> = options.iter().map(|l| json!({"label": l, "description": "Why it might be this"})).collect();
        json!({"picker": picker, "questions": [{"question": q, "header": "", "multi": false, "options": options}]})
    }

    /// Every alert in docs/phone-api/pushes.json, made here from what the board knows.
    #[test]
    fn says_what_the_contract_says() {
        for f in fixtures() {
            let (name, p) = (f["name"].as_str().unwrap(), &f["payload"]);
            let tb = &p["tb"];
            if let Some(keys) = tb["withdraw"].as_array() {
                let keys: Vec<String> = keys.iter().map(|k| k.as_str().unwrap().to_string()).collect();
                assert_eq!(&withdrawal(MAC, &keys), p, "{name}");
                continue;
            }
            let text = |v: &Value| v.as_str().map(str::to_string);
            let goal_name = match name {
                "approve: stage" => Some("Faster search"),
                "approve: plan" => Some("Order emails"),
                "broken: planned, but it didn't run" => Some("Add a dark theme"),
                "finished: goal" => Some("Guest checkout"),
                _ => None,
            };
            let project = tb["project"].as_str();
            let about = About { mac: "Studio", key: text(&tb["key"]).unwrap(), re: text(&tb["ref"]), goal: text(&tb["goal"]), goal_name, project };
            let q = |a: About, picker, q: &str, options: &[&str]| a.question(q, &ask(picker, q, options));
            let a = match name {
                "question: no options" => about.question("What should the menu call it?", &Value::Null),
                "question: one option" => q(about, false, "Remove the old gift page?", &["Yes, remove it"]),
                "question: two options" => q(about, false, "Which page should it link from?", &["Cart", "Account"]),
                "question: three options" => q(about, false, "What's the most a card can hold?", &["$100", "$500", "No limit"]),
                "pick: one option" => q(about, true, "Send one to the test address?", &["Send it"]),
                "pick: two options" => q(about, true, "Which currencies should cards support first?", &["US dollars only", "Dollars and euros"]),
                "pick: three options" => q(about, true, "Which colour?", &["Green", "Gold", "Black"]),
                "question: opens in the app" => q(about, false, "Which emails should go out?", &["a", "b", "c", "d", "e"]),
                "approve: design" => about.design("Design the balance screen"),
                "approve: todo" => about.todo("Make a payment account"),
                "approve: stage" => about.stage(1, 2),
                "approve: plan" => about.plan_ready(tb["plan"].as_i64(), 4),
                "broken: task" => about.task_failed("Move images to the new store", "the store refused the upload."),
                "broken: terminal" => about.terminal_closed("Tidy the settings page"),
                "broken: release" => about.release_failed("v2.4.0", "the upload step timed out."),
                "broken: plan" => about.plan_failed(7, "Email people when their order ships, with a link to track it."),
                "broken: planned, but it didn't run" => about.plan_dropped(6, "two tasks change the same file at once."),
                "broken: urgent" => about.main_broken("3 tests fail in checkout."),
                "idle: idle" => about.idle(2),
                "finished: goal" => about.finished("People can buy without an account."),
                other => panic!("the contract has a push this doesn't make: {other}"),
            };
            assert_eq!(&a.payload(MAC), p, "{name}");
        }
    }

    #[test]
    fn code_paths_and_links_never_leave_the_mac() {
        let said = plain("Should `Db::open` in crates/taskboardd/src/db.rs keep **user_version**? See https://example.com/a/b?c=1.\n```rust\nlet secret = 1;\n```\nOr ~/Development/x");
        assert_eq!(said, "Should … in … keep …? See a link Or …");
        for kept in ["Cart and/or Account?", "Use 10/30 days, v2.4.0?", "Keep `main` as it is?", "Is Node.js fine, e.g. on a server?", "It's 3.5 GB (about 1/2)."] {
            assert_eq!(plain(kept), kept.replace('`', ""), "{kept}");
        }
        for cut in ["/etc/hosts", "src/apns", "./run", "config.toml", "a/b/c", "run()", "phone_push"] {
            assert_eq!(plain(&format!("Look at {cut} now")), "Look at … now", "{cut}");
        }
    }

    #[test]
    fn a_long_question_is_cut_but_its_options_arent() {
        let about = || About { mac: "Studio", key: "k_1".into(), re: Some("T1".into()), project: Some("webapp"), ..Default::default() };
        for long in ["Which one? ".repeat(900), "„Ünï“ 🚀 \"q\" ".repeat(900)] {
            let a = about().question(&long, &ask(false, &long, &["Cart", "Account"]));
            let p = a.payload(MAC);
            let n = p.to_string().len();
            assert!(n <= MOST && n > MOST - 200, "{n}");
            assert!(p["aps"]["alert"]["body"].as_str().unwrap().ends_with("…\n1. Cart\n2. Account"));
            assert_eq!(p["aps"]["alert"]["subtitle"], "webapp");
        }
    }

    #[test]
    fn a_long_project_is_clipped_and_still_fits() {
        let (project, option) = ("🚀".repeat(400), "\"".repeat(OPTIONS_MOST / 8 - 2));
        let about = About { mac: "Studio", key: "k_1".into(), project: Some(&project), ..Default::default() };
        let p = about.question("", &ask(false, &"Which one? ".repeat(900), &[&option, &option])).payload(MAC);
        let n = p.to_string().len();
        assert!(n <= MOST, "{n}");
        assert_eq!(p["tb"]["ask"]["options"], json!([option, option]));
        assert_eq!(p["aps"]["alert"]["subtitle"], format!("{}…", "🚀".repeat(LINE_MOST - 1)));
        assert_eq!(p["tb"]["project"], p["aps"]["alert"]["subtitle"]);
    }

    #[test]
    fn the_project_is_plain_and_left_out_when_there_isnt_one() {
        let of = |project| About { mac: "Studio", key: "k_1".into(), project, ..Default::default() }.todo("Pay").payload(MAC);
        let p = of(Some("see src/main.rs"));
        assert_eq!((&p["aps"]["alert"]["subtitle"], &p["tb"]["project"]), (&json!("see …"), &json!("see …")));
        for none in [None, Some("")] {
            let p = of(none);
            assert!(p["aps"]["alert"].get("subtitle").is_none() && p["tb"]["project"].is_null());
        }
    }

    #[test]
    fn what_buttons_cant_answer_opens_the_app() {
        let about = || About { mac: "Studio", key: "k_1".into(), ..Default::default() };
        let of = |a: &Value| about().question("q", a).payload(MAC);
        let open = |p: &Value| p["aps"]["category"] == "tb.question.open" && p["tb"]["ask"]["options"] == json!([]);
        assert!(open(&of(&ask(false, "Which file?", &["Keep src/main.rs", "Drop it"]))), "an option with a path");
        assert!(open(&of(&ask(false, "Which?", &[&"long ".repeat(300)]))), "an option too long to show");
        let mut multi = ask(true, "Which sizes?", &["S", "M"]);
        multi["questions"][0]["multi"] = json!(true);
        assert!(open(&of(&multi)));
        let mut two = ask(true, "Which fruit?", &["Apple"]);
        two["questions"].as_array_mut().unwrap().push(json!({"question": "Which size?", "options": []}));
        let p = of(&two);
        assert!(open(&p));
        assert_eq!(p["aps"]["alert"]["body"], "Which fruit? And 1 more question.");
        assert_eq!(p["tb"]["ask"]["picker"], true);
    }
}
