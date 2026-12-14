//! The merge move: what a ticket gets once its PR merges. It moves to `[jira] merged`, gets
//! `[jira] merged_labels` added to the labels it has (Jira sets the whole list, so they're added, not
//! set), and `[jira] merged_fields` set on the move. Through headless Claude (`via = "claude"`) the job
//! also reads `[jira] ticket_guide` first and follows its rules for a merged ticket: one that says the
//! ticket mustn't move yet holds it, and the task's log says which rule did. Over REST nothing reads
//! the guide. A merge with a note for testers runs this after its comments (`merged_note.rs`).

use serde_json::{json, Map, Value};

use crate::app::App;
use crate::jira::{Conn, JiraError};
use crate::util::*;
use crate::{board, jira};

type JiraResult<T> = std::result::Result<T, JiraError>;

/// `[jira] merged_labels`, trimmed, without blanks or repeats.
pub fn labels(app: &App) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in app.cfg.jira.merged_labels.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == l) {
            out.push(l.to_string());
        }
    }
    out
}

/// `[jira] merged_fields` as Jira's REST API takes them.
pub fn fields(app: &App) -> Map<String, Value> {
    app.cfg.jira.merged_fields.iter().map(|(k, v)| (k.trim().to_string(), serde_json::to_value(v).unwrap_or(Value::Null))).filter(|(k, _)| !k.is_empty()).collect()
}

/// Whether the merge move reads the ticket guide: through Claude, with a guide set.
pub fn reads_guide(app: &App) -> bool {
    app.cfg.jira_via_claude() && jira::guide(app).is_some()
}

/// The merge move's own job args, merged into a `transition` or `merged_note` job.
pub fn args(app: &App) -> Value {
    json!({"merge": true, "labels": labels(app), "fields": fields(app)})
}

/// The merge move for a task whose ticket gets no note for testers: the "PR #n was merged" line, the
/// move, the labels and the fields. With none of those to add it's the plain move it always was.
pub fn request(app: &App, t: &Row, comment: &str) -> Result<Option<i64>> {
    if !app.cfg.jira_on() || !has(t.s("jira_key")) || !t.b("jira_sync") {
        return Ok(None);
    }
    let status = app.cfg.jira.merged.trim().to_string();
    let extras = !labels(app).is_empty() || (!status.is_empty() && (!fields(app).is_empty() || reads_guide(app)));
    if !extras {
        return board::jira_keep_in_step(app, t, Some(&status), Some(comment));
    }
    let mut a = json!({"op": "transition", "key": t.st("jira_key"), "status": status, "comment": comment, "by": "board"});
    for (k, v) in args(app).as_object().cloned().unwrap_or_default() {
        a[k] = v;
    }
    jira::request_job(app, a, json!({"task": t.id()})).map(Some)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// Runs the merge move of job `a` (`status`, `labels`, `fields`), with `comment` after it. The status
/// it ends in (None when it had no move to make) and the job's extra result, `{merge}`: the labels added, the
/// fields set, and through Claude what the ticket guide's rules said (`guide`) and whether one held the
/// ticket where it is (`held`, `held_by`).
pub(crate) fn run(app: &App, c: &Conn, key: &str, a: &Row, comment: Option<&str>) -> JiraResult<(Option<String>, Value)> {
    let target = a.st("status").trim().to_string();
    let labels = strings(&a.v("labels"));
    let fields = a.v("fields").as_object().cloned().unwrap_or_default();
    let comment = comment.filter(|c| !c.trim().is_empty());
    let mut done = json!({"labels": labels, "fields": fields.keys().collect::<Vec<_>>()});
    if target.is_empty() {
        done["fields"] = json!([]);
    }
    let cr = match c {
        Conn::Rest(cr) => cr,
        Conn::Claude => {
            let guide = jira::guide(app).filter(|_| !target.is_empty());
            let reads = guide.is_some();
            if target.is_empty() && labels.is_empty() {
                if let Some(text) = comment {
                    jira::add_comment(app, c, key, text)?;
                }
                return Ok((None, Value::Null));
            }
            let d = jira::claude(
                app,
                "transition",
                json!({"key": key, "status": target, "comment": comment, "labels": labels, "fields": if target.is_empty() { Map::new() } else { fields }, "guide": guide}),
            )?;
            let held = d["held"] == true;
            if held {
                done["labels"] = json!([]);
                done["fields"] = json!([]);
                done["held"] = json!(true);
                done["held_by"] = json!(one_line(d["held_by"].as_str().unwrap_or("a rule in the ticket guide"), 300));
            }
            if reads {
                let said = d["guide"].as_str().map(|g| one_line(g, 300)).filter(|g| !g.is_empty());
                done["guide"] = json!(said.unwrap_or_else(|| "read it".into()));
            }
            let st = d["status"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string());
            let st = if held { st } else { st.or(Some(target.clone())).filter(|s| !s.is_empty()) };
            return Ok((st, json!({"merge": done})));
        }
    };
    if !labels.is_empty() {
        let add: Vec<Value> = labels.iter().map(|l| json!({"add": l})).collect();
        jira::call(app, cr, "PUT", &format!("issue/{key}"), Some(json!({"update": {"labels": add}})))?;
    }
    if target.is_empty() {
        if let Some(text) = comment {
            jira::add_comment(app, c, key, text)?;
        }
        return Ok((None, json!({"merge": done})));
    }
    let now = jira::status_of(app, c, key)?;
    let moved = if now.eq_ignore_ascii_case(&target) {
        done["fields"] = json!([]);
        now
    } else {
        let ts = jira::call(app, cr, "GET", &format!("issue/{key}/transitions?expand=transitions.fields"), None)?;
        let list = ts["transitions"].as_array().cloned().unwrap_or_default();
        let t = jira::pick_transition(key, &now, &target, &list)?;
        let (on_move, rest) = split_fields(&fields, &t["fields"]);
        if !rest.is_empty() {
            let meta = jira::call(app, cr, "GET", &format!("issue/{key}/editmeta"), None)?;
            let edit = for_edit(&rest, &meta["fields"])
                .map_err(|missing| JiraError::new(format!("{key}'s move to {target} can't set {}: it's on neither the move's screen nor the edit screen", missing.join(", "))))?;
            jira::call(app, cr, "PUT", &format!("issue/{key}"), Some(json!({"fields": edit})))?;
        }
        let mut body = json!({"transition": {"id": t["id"]}});
        if !on_move.is_empty() {
            body["fields"] = Value::Object(on_move);
        }
        jira::call(app, cr, "POST", &format!("issue/{key}/transitions"), Some(body))?;
        t["to"]["name"].as_str().unwrap_or(&target).to_string()
    };
    if let Some(text) = comment {
        jira::add_comment(app, c, key, text)?;
    }
    Ok((Some(moved), json!({"merge": done})))
}

/// A field Jira keeps as rich text (ADF): a paragraph custom field, or the description or environment.
fn rich(meta: &Value) -> bool {
    let s = &meta["schema"];
    s["custom"].as_str().is_some_and(|c| c.ends_with(":textarea")) || matches!(s["system"].as_str(), Some("description") | Some("environment"))
}

/// A field's value as Jira takes it: text for a rich-text field becomes ADF.
fn shaped(v: &Value, meta: &Value) -> Value {
    match v.as_str() {
        Some(text) if rich(meta) => crate::adf::from_markdown(text),
        _ => v.clone(),
    }
}

/// `fields` split into the ones the move's screen takes (`screen`: a transition's `fields`, shaped
/// for Jira) and the rest.
pub fn split_fields(fields: &Map<String, Value>, screen: &Value) -> (Map<String, Value>, Map<String, Value>) {
    let mut on_move = Map::new();
    let mut rest = Map::new();
    for (k, v) in fields {
        match screen.get(k) {
            Some(meta) => on_move.insert(k.clone(), shaped(v, meta)),
            None => rest.insert(k.clone(), v.clone()),
        };
    }
    (on_move, rest)
}

/// The fields the move's screen doesn't take, for an edit just before it (`edit`: editmeta's
/// `fields`), or the ones the edit screen doesn't take either.
pub fn for_edit(rest: &Map<String, Value>, edit: &Value) -> std::result::Result<Map<String, Value>, Vec<String>> {
    let missing: Vec<String> = rest.keys().filter(|k| edit.get(k.as_str()).is_none()).cloned().collect();
    if !missing.is_empty() {
        return Err(missing);
    }
    Ok(rest.iter().map(|(k, v)| (k.clone(), shaped(v, &edit[k.as_str()]))).collect())
}

/// The task log's line for a merge move job that did more than move (`merge`: its result), or None.
pub fn describe(op: &str, key: Option<&str>, status: Option<&str>, merge: &Value) -> Option<String> {
    if !merge.is_object() {
        return None;
    }
    let key = key.unwrap_or("the ticket");
    let noted = op == "merged_note";
    if merge["held"] == true {
        let kept = match status {
            Some(s) => format!("kept {key} in {s}"),
            None => format!("kept {key} where it is"),
        };
        let line = if noted { format!("Posted the note for testers on {key} and {kept}") } else { format!("{}{}", kept[..1].to_uppercase(), &kept[1..]) };
        return Some(format!("{line}. Ticket guide: {}", merge["held_by"].as_str().unwrap_or("it mustn't move yet").trim_end_matches('.')));
    }
    let labels = strings(&merge["labels"]);
    let fields = strings(&merge["fields"]);
    let guide = merge["guide"].as_str().filter(|g| !g.trim().is_empty());
    if labels.is_empty() && fields.is_empty() && guide.is_none() {
        return None;
    }
    let mut line = match (noted, status) {
        (true, Some(s)) => format!("Posted the note for testers on {key} and moved it to {s}"),
        (true, None) => format!("Posted the note for testers on {key}"),
        (false, Some(s)) => format!("Moved {key} to {s}"),
        (false, None) => format!("Left {key} where it is"),
    };
    if !labels.is_empty() {
        line += &format!(", added the label{} {}", if labels.len() == 1 { "" } else { "s" }, labels.join(", "));
    }
    if !fields.is_empty() {
        line += &format!(", set {}", fields.join(", "));
    }
    if let Some(g) = guide {
        line += &format!(". Ticket guide: {}", g.trim_end_matches('.'));
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn fields_on_the_moves_screen_go_with_it_and_rich_text_becomes_adf() {
        let fields = map(json!({"resolution": {"name": "Done"}, "customfield_1": "Merged. QA tests it later.", "customfield_2": "x"}));
        let screen = json!({"resolution": {"schema": {"type": "resolution", "system": "resolution"}},
                            "customfield_1": {"schema": {"type": "string", "custom": "com.atlassian.jira.plugin.system.customfieldtypes:textarea"}}});
        let (on_move, rest) = split_fields(&fields, &screen);
        assert_eq!(on_move["resolution"], json!({"name": "Done"}));
        assert_eq!(on_move["customfield_1"]["type"], "doc");
        assert_eq!(rest, map(json!({"customfield_2": "x"})));
    }

    #[test]
    fn the_rest_is_set_by_an_edit_or_named_when_nothing_takes_it() {
        let rest = map(json!({"customfield_2": "x", "customfield_3": "y"}));
        let edit = json!({"customfield_2": {"schema": {"type": "string", "custom": "com.atlassian.jira.plugin.system.customfieldtypes:textfield"}}});
        assert_eq!(for_edit(&rest, &edit), Err(vec!["customfield_3".to_string()]));
        let both = json!({"customfield_2": {}, "customfield_3": {}});
        assert_eq!(for_edit(&rest, &both), Ok(rest.clone()));
    }

    #[test]
    fn the_log_line_says_what_the_move_added_and_what_held_it() {
        let m = json!({"labels": ["qa"], "fields": ["customfield_1"], "guide": "No subtasks; not in a released version."});
        assert_eq!(
            describe("merged_note", Some("PROJ-4"), Some("Done"), &m).unwrap(),
            "Posted the note for testers on PROJ-4 and moved it to Done, added the label qa, set customfield_1. Ticket guide: No subtasks; not in a released version"
        );
        let held = json!({"labels": [], "fields": [], "held": true, "held_by": "A parent doesn't move while a subtask is open."});
        assert_eq!(
            describe("transition", Some("PROJ-4"), Some("In Review"), &held).unwrap(),
            "Kept PROJ-4 in In Review. Ticket guide: A parent doesn't move while a subtask is open"
        );
        assert_eq!(describe("transition", Some("PROJ-4"), Some("Done"), &json!({"labels": [], "fields": []})), None);
        assert_eq!(describe("transition", Some("PROJ-4"), Some("Done"), &Value::Null), None);
    }
}
