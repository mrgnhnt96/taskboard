//! A task gives its devices back as soon as it's done with them: its own `tb device stop` returns one,
//! and the board takes back one it hasn't worked for a while, so the next task can have it.

use serde_json::json;
use taskboardd::devadapter;
use taskboardd::devices;
use taskboardd::devreturn::{self, RETURN_AFTER_MINS};
use taskboardd::util::advance_clock;

use super::device_park::{board_with, Board};

const AFTER: f64 = RETURN_AFTER_MINS * 60.0;

fn on() -> Board {
    board_with(&["s1", "s2"], |c| c.devices.return_after_mins = None)
}

fn sweep(b: &Board, running: &str) {
    let running = running.to_string();
    devreturn::sweep_using(&b.app, &b.tools, &move || running.clone()).unwrap();
}

fn power(b: &Board, action: &str, t: i64) -> Result<serde_json::Value, String> {
    devadapter::power_with(&b.app, &b.tools, &json!({"action": action, "task": format!("T{t}")})).map_err(|e| e.message)
}

#[test]
fn a_task_s_stop_gives_the_device_back_and_its_start_borrows_again() {
    let b = on();
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()]);

    let out = power(&b, "stop", t).unwrap();
    assert_eq!(out["returned"], true);
    assert_eq!(b.state("sim-a"), "shut down");
    assert!(devices::lent(&b.app, t).unwrap().is_empty(), "given back at once");
    assert_eq!(b.events(t, "Gave sim-a back to the pool"), 1);
    devices::top_up(&b.app).unwrap();
    assert!(devices::lent(&b.app, t).unwrap().is_empty(), "a top-up doesn't lend it straight back");

    power(&b, "start", t).unwrap();
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "borrowed again");
    assert_eq!(b.state("sim-a"), "booted");
}

#[test]
fn a_device_given_back_goes_to_the_task_waiting_for_one() {
    let b = on();
    b.sim("sim-a", "AAAA-1111");
    let t1 = b.running("s1", "First", "ios");
    let t2 = b.post("/tasks", json!({"title": "Second", "detail": "Do it.", "project": "webapp", "devices": "ios"}))["id"].as_i64().unwrap();
    b.report("s2", "tb.take", json!({"task": format!("T{t2}")}));
    assert!(devices::lent(&b.app, t2).unwrap().is_empty(), "T1 has it");

    power(&b, "stop", t1).unwrap();
    devices::top_up(&b.app).unwrap();
    assert_eq!(devices::lent(&b.app, t2).unwrap(), vec!["sim-a".to_string()]);
    let err = power(&b, "start", t1).unwrap_err();
    assert!(err.contains("none to borrow again"), "{err}");
}

#[test]
fn the_board_takes_back_a_device_its_task_stopped_using() {
    let b = on();
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");

    advance_clock(AFTER - 60.0);
    sweep(&b, "");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "not long enough yet");

    advance_clock(120.0);
    sweep(&b, "");
    assert!(devices::lent(&b.app, t).unwrap().is_empty());
    assert_eq!(b.state("sim-a"), "shut down");
    assert_eq!(b.events(t, "Gave sim-a back to the pool: unused for 10 minutes"), 1);

    let ctx = b.report("s1", "hook.prompt", json!({"prompt": "next"})).to_string();
    assert!(ctx.contains("The board gave sim-a back to the pool") && ctx.contains("device start borrows one"), "{ctx}");
    let again = b.report("s1", "hook.prompt", json!({"prompt": "again"})).to_string();
    assert!(!again.contains("gave sim-a back"), "told once: {again}");
}

#[test]
fn device_calls_keep_the_device_lent() {
    let b = on();
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");

    b.report("s1", "hook.tool_start", json!({"tool": "Bash", "tool_use_id": "u1", "device": true}));
    advance_clock(AFTER + 60.0);
    sweep(&b, "");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "a device call still running");

    b.report("s1", "hook.tool_end", json!({"tool": "Bash", "tool_use_id": "u1", "device": true, "tree": {"head": "x"}}));
    advance_clock(AFTER - 60.0);
    sweep(&b, "");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "used when the call ended");

    advance_clock(120.0);
    sweep(&b, "flutter run -d AAAA-1111");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "a process naming its target counts as use");
    advance_clock(AFTER - 60.0);
    sweep(&b, "");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "its use was stamped then");

    advance_clock(120.0);
    sweep(&b, "");
    assert!(devices::lent(&b.app, t).unwrap().is_empty());
}

#[test]
fn zero_minutes_keeps_devices_to_the_task_s_end() {
    let b = board_with(&["s1"], |c| c.devices.return_after_mins = Some(0.0));
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");
    advance_clock(AFTER * 6.0);
    sweep(&b, "");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()]);
}
