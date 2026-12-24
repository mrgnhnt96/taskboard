//! docs/PHONE-API.md and the fixtures in docs/phone-api agree with each other and with the daemon's routes.

use std::collections::BTreeSet;
use std::net::IpAddr;

use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64},
    Engine,
};
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;

const DOC: &str = include_str!("../../../../docs/PHONE-API.md");

macro_rules! fixture {
    ($name:literal) => {
        serde_json::from_str::<Value>(include_str!(concat!("../../../../docs/phone-api/", $name))).unwrap()
    };
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("no {key} in {v}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not a list: {v}"))
}

fn words(v: &Value) -> BTreeSet<String> {
    list(v).iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

/// The part of the contract under a heading, down to the next one of its level or higher.
fn section(heading: &str) -> &'static str {
    let level = heading.split(' ').next().unwrap().len();
    let start = DOC.find(&format!("\n{heading}\n")).unwrap_or_else(|| panic!("no {heading}")) + heading.len() + 2;
    let mut fenced = false;
    let mut end = start;
    for line in DOC[start..].split_inclusive('\n') {
        fenced ^= line.starts_with("```");
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if !fenced && hashes > 0 && hashes <= level && line[hashes..].starts_with(' ') {
            break;
        }
        end += line.len();
    }
    &DOC[start..end]
}

/// The code words in the first cell of each table row, with the whole row.
fn rows(part: &str) -> Vec<(Vec<String>, &str)> {
    part.lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| (l.split('|').nth(1).unwrap().split('`').skip(1).step_by(2).map(String::from).collect(), l))
        .collect()
}

fn sha(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn holds(lines: &str, sig: &str, key: &str) -> bool {
    let key = VerifyingKey::from_sec1_bytes(&B64.decode(key).unwrap()).unwrap();
    let sig = B64.decode(sig).unwrap();
    assert_eq!(sig.len(), 64);
    key.verify(lines.as_bytes(), &Signature::from_slice(&sig).unwrap()).is_ok()
}

/// What a daemon works out from the request as it arrived, and whether each signature holds over it.
fn check(c: &Value, mac: &str, request_key: &str, face_key: &str) -> (bool, Option<bool>) {
    let h = &c["headers"];
    let lines = |domain: &str| {
        [
            domain,
            mac,
            text(h, "X-Phone-Id"),
            text(c, "method"),
            text(c, "target"),
            &sha(c["body"].as_str().unwrap_or("")),
            text(h, "X-Phone-Time"),
            h["X-Phone-Nonce"].as_str().unwrap_or(""),
        ]
        .join("\n")
    };
    (
        holds(&lines("taskboard-phone-v1"), text(h, "X-Phone-Signature"), request_key),
        h["X-Phone-Face-Signature"].as_str().map(|sig| holds(&lines("taskboard-phone-face-v1"), sig, face_key)),
    )
}

/// Whether an app takes an address as the Mac's, by the rules under "Which addresses each build takes".
fn takes(field: &str, url: &str, debug: bool) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => (host, true),
        _ => (rest, false),
    };
    if field == "away_url" {
        return scheme == "https" && host.ends_with(".ts.net");
    }
    if debug && port && ["localhost", "127.0.0.1"].contains(&host) {
        return ["http", "https"].contains(&scheme);
    }
    let private = match host.trim_matches(['[', ']']).parse() {
        Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.segments()[0] & 0xfe00 == 0xfc00,
        Err(_) => false,
    };
    scheme == "https" && port && private
}

/// Every Mac object in a fixture, however deep.
fn macs<'a>(v: &'a Value, found: &mut Vec<&'a Value>) {
    if v.get("min_api").is_some() {
        found.push(v);
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| macs(x, found)),
        Value::Object(o) => o.values().for_each(|x| macs(x, found)),
        _ => {}
    }
}

#[test]
fn addresses_and_the_certificate_follow_the_rules() {
    let f = fixture!("connection.json");
    let der = STANDARD.decode(text(&f["certificate"], "der")).unwrap();
    let cert = text(&f["certificate"], "fingerprint");
    assert_eq!(cert, B64.encode(Sha256::digest(der)));
    for a in list(&f["addresses"]) {
        for (build, debug) in [("release", false), ("debug", true)] {
            assert_eq!(takes(text(a, "field"), text(a, "url"), debug), a[build] == true, "{build}: {a}");
        }
    }
    let saved = &f["bonjour"]["saved"];
    assert_eq!(text(saved, "cert"), cert);
    for b in list(&f["bonjour"]["found"]) {
        let same = b["record"]["mac"] == saved["mac"] && b["record"]["cert"] == saved["cert"];
        assert_eq!(b["matches"] == true, same, "{b}");
    }
    assert!(section("### Finding the Mac again").contains(text(&f["bonjour"], "service")));

    let fixtures = [fixture!("reads.json"), fixture!("stream.json"), fixture!("pairing.json")];
    let mut all = vec![];
    fixtures.iter().for_each(|v| macs(v, &mut all));
    assert!(!all.is_empty());
    for m in all {
        assert!(takes("local_url", text(m, "local_url"), false), "{m}");
        assert!(m["away_url"].is_null() || takes("away_url", text(m, "away_url"), false), "{m}");
    }
}

#[test]
fn the_app_picks_a_way_in_or_says_why_not() {
    let documented: BTreeSet<String> = rows(section("### When the Mac can't be reached")).into_iter().flat_map(|(first, _)| first).collect();
    let mut seen = BTreeSet::new();
    for c in list(&fixture!("connection.json")["reach"]) {
        let connects = words(&c["connects"]);
        let uses = ["local_url", "bonjour", "away_url"].into_iter().find(|w| connects.contains(*w));
        assert_eq!(c["uses"].as_str(), uses, "{c}");
        let (local, away) = (c["on_local_network"] == true, !c["away_url"].is_null());
        assert!(away || !connects.contains("away_url"), "{c}");
        let reason = match uses {
            Some(_) => None,
            None if !local && !away => Some("away"),
            None if c["permission"] == false => Some("no_permission"),
            None if !away => Some("not_found"),
            None => Some("no_answer"),
        };
        assert_eq!(c["reason"].as_str(), reason, "{c}");
        seen.extend(reason.map(String::from));
    }
    assert_eq!(seen, documented);
}

#[test]
fn signatures_hold_and_fail_as_stated() {
    let f = fixture!("signing.json");
    let (request, face) = (text(&f["keys"]["request"], "public"), text(&f["keys"]["face"], "public"));
    for c in list(&f["cases"]) {
        let name = text(c, "name");
        let code = c["code"].as_str();
        let (ok, face_ok) = check(c, text(&f, "mac"), request, face);
        assert_eq!(ok, code != Some("bad_signature"), "{name}");
        if let Some(face_ok) = face_ok {
            assert_eq!(face_ok, code != Some("needs_face_id"), "{name}");
        }
        let off = (text(&c["headers"], "X-Phone-Time").parse::<i64>().unwrap() - f["now"].as_i64().unwrap()).abs();
        assert_eq!(off > 60_000, code == Some("clock"), "{name}");
        assert_eq!(list(&f["seen"]).contains(&c["headers"]["X-Phone-Nonce"]), code == Some("replayed"), "{name}");
        assert_eq!(c["status"] == 200, code.is_none(), "{name}");
        if c.get("signed").is_none() {
            assert!(holds(text(c, "lines"), text(&c["headers"], "X-Phone-Signature"), request), "{name}: lines");
            assert_eq!(text(c, "body_sha256"), sha(c["body"].as_str().unwrap_or("")), "{name}");
        }
    }
}

#[test]
fn pairing_proves_both_keys_and_shows_one_number() {
    let f = fixture!("pairing.json");
    let c = &f["request"];
    let body: Value = serde_json::from_str(text(c, "body")).unwrap();
    let (request, face) = (text(&body["request_key"], "public"), text(&body["face_key"], "public"));
    assert_eq!(check(c, text(&f, "mac"), request, face), (true, Some(true)));

    let lines = ["taskboard-pair-check-v1", text(&body, "code"), request, face].join("\n");
    let hash = Sha256::digest(lines.as_bytes());
    let digits = format!("{:06}", u32::from_be_bytes(hash[..4].try_into().unwrap()) % 1_000_000);
    assert_eq!(text(&f, "check"), digits);
    for e in list(&f["answers"]).iter().filter_map(|a| a["events"].as_array()).flatten().filter(|e| e["event"] == "waiting") {
        assert_eq!(text(&e["data"], "check"), digits);
    }
    for l in list(&f["links"]) {
        assert!(text(l, "link").starts_with("taskboard-pair://v1?mac=") && text(l, "link").contains(text(l, "mac")), "{l}");
        assert_eq!(text(l, "code"), text(&body, "code"));
        assert!(takes("local_url", text(l, "url"), true), "{l}");
        assert_eq!(takes("local_url", text(l, "url"), false), l["release_app"] == true, "{l}");
        let cert = text(l, "link").split_once("&cert=").map(|(_, rest)| rest.split('&').next().unwrap());
        assert_eq!(cert, l["cert"].as_str(), "{l}");
        assert_eq!(cert.is_some(), text(l, "url").starts_with("https://"), "{l}");
        assert_eq!(B64.decode(text(l, "code")).unwrap().len(), 32);
    }
}

#[test]
fn the_contract_lists_the_same_routes_as_the_fixture() {
    let f = fixture!("routes.json");
    let mut said = BTreeSet::new();
    for (first, row) in ["## Reads", "## Actions"].iter().flat_map(|h| rows(section(h))) {
        let route = list(&f["routes"]).iter().find(|r| format!("{} {}", text(r, "method"), text(r, "path")) == first[0]);
        let route = route.unwrap_or_else(|| panic!("{} isn't in routes.json", first[0]));
        if text(route, "method") == "POST" {
            let row = row.replace("\\|", "/");
            assert_eq!(row.split('|').nth(3).unwrap().trim(), text(route, "face"), "Face ID: {row}");
        }
        assert!(said.insert(first[0].clone()), "{} is listed twice", first[0]);
    }
    let listed: BTreeSet<String> = list(&f["routes"]).iter().map(|r| format!("{} {}", text(r, "method"), text(r, "path"))).collect();
    assert_eq!(said, listed);
}

#[test]
fn reused_routes_are_in_the_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    let query: Query = [(api::FROM.to_string(), "app".to_string())].into_iter().collect();
    for r in list(&fixture!("routes.json")["routes"]).iter().filter(|r| r["new"] == false) {
        // Files are served by the web layer, not the dispatcher.
        if text(r, "path").starts_with("/tasks/files") {
            continue;
        }
        let path = text(r, "path").replace("ideas/:ref", "ideas/I999").replace(":id", "999").replace(":n", "1");
        if let Err(e) = api::dispatch(&app, text(r, "method"), &path, &query, &json!({})) {
            assert_ne!(e.message, "There's nothing at that address.", "{} {path}", text(r, "method"));
        }
    }
}

#[test]
fn every_route_has_examples_that_keep_its_rules() {
    let routes = fixture!("routes.json");
    let (reads, actions) = (fixture!("reads.json"), fixture!("actions.json"));
    for r in list(&routes["routes"]) {
        let (path, get) = (text(r, "path"), r["method"] == "GET");
        let examples: Vec<&Value> = list(if get { &reads } else { &actions }).iter().filter(|e| e["route"] == path).collect();
        assert!(!examples.is_empty(), "no example of {path}");
        // A file's own bytes are the body, so what it is goes in the query.
        let queried = get || r["body"].is_null();
        let (allowed, required) = (words(&r[if queried { "query" } else { "body" }]), words(&r["required"]));
        assert!(required.is_subset(&allowed), "{path}");
        for e in &examples {
            let sent: BTreeSet<String> = if queried {
                let query = text(e, "target").split_once('?').map_or("", |(_, q)| q);
                query.split('&').filter(|p| !p.is_empty()).map(|p| p.split('=').next().unwrap().to_string()).collect()
            } else {
                e["body"].as_object().unwrap().keys().cloned().collect()
            };
            assert!(sent.is_subset(&allowed) && required.is_subset(&sent), "{path} sends {sent:?}");
            if let Some(file) = e["file"].as_str() {
                assert!(text(e, "target").ends_with(&format!("&sha256={}", sha(file))), "{path}");
                assert_eq!(e["answer"]["file"]["bytes"], file.len(), "{path}");
            }
        }
        if !get {
            let faces: BTreeSet<bool> = examples.iter().map(|e| e["face"].as_bool().unwrap()).collect();
            let want = match text(r, "face") {
                "yes" => BTreeSet::from([true]),
                "no" => BTreeSet::from([false]),
                _ => BTreeSet::from([false, true]),
            };
            assert_eq!(faces, want, "{path}");
            assert_eq!(r["for"] == true, required.contains("for"), "{path}");
        }
    }
    for e in list(&reads).iter().chain(list(&actions)) {
        assert!(list(&routes["routes"]).iter().any(|r| r["path"] == e["route"]), "{} isn't a route", e["route"]);
    }
}

#[test]
fn an_action_is_taken_only_when_its_item_offers_it() {
    let reads = fixture!("reads.json");
    let items: Vec<&Value> = list(&reads).iter().filter(|e| ["/phone/needs", "/phone/needs/held"].contains(&text(e, "route"))).flat_map(|e| list(&e["answer"]["items"])).collect();
    let mut refused = 0;
    for e in list(&fixture!("actions.json")).iter().filter(|e| e["body"].get("for").is_some()) {
        let (path, body) = (text(e, "route"), &e["body"]);
        let item = items.iter().find(|i| i["key"] == body["for"]).unwrap_or_else(|| panic!("{path}: no item {}", body["for"]));
        let action = match path.rsplit('/').next().unwrap() {
            "answer" if body["when"] == "morning" => "answer_later",
            "pick" if body["when"] == "morning" => "pick_later",
            "take-back" => "take_back",
            "did" => "done",
            "owner-answer" => text(body, "answer"),
            last => last,
        };
        let number = &text(item, "ref")[1..];
        assert_eq!(text(e, "target").split('/').nth(4), Some(number), "{path}");
        let offered = words(&item["can"]).contains(action);
        assert_eq!(e["status"] == 200, offered, "{path} {action}");
        if !offered {
            assert_eq!(e["answer"]["code"], "conflict", "{path} {action}");
            refused += 1;
        }
    }
    assert!(refused > 0);
}

#[test]
fn the_mac_counts_what_the_needs_list_holds() {
    let reads = fixture!("reads.json");
    let answer = |target: &str| &list(&reads).iter().find(|e| e["target"] == target).unwrap()["answer"];
    let needs = answer("/tasks/api/phone/needs");
    assert_eq!(needs["total"], list(&needs["items"]).len());
    assert_eq!(answer("/tasks/api/phone/mac")["needs"], needs["total"]);
}

#[test]
fn cut_text_can_be_read_by_the_names_in_the_table() {
    let table = section("### Text that was cut");
    for e in list(&fixture!("reads.json")).iter().filter(|e| e["route"] == "/phone/text") {
        let query: Vec<&str> = text(e, "target").split_once('?').unwrap().1.split('&').map(|p| p.split_once('=').unwrap().1).collect();
        let thing = match query[0] {
            of if of.starts_with("plan:") => "Goal plan",
            of if of.starts_with("k_") => "Needs item",
            _ => "Task",
        };
        let row = table.lines().find(|l| l.starts_with(&format!("| {thing} |"))).unwrap();
        assert!(row.contains(&format!("`{}`", query[1])), "{thing} {}", query[1]);
    }
}

#[test]
fn stream_text_holds_the_events_it_says() {
    let documented: BTreeSet<String> = rows(section("## Event stream")).into_iter().flat_map(|(first, _)| first).collect();
    let mut seen = BTreeSet::new();
    for s in list(&fixture!("stream.json")) {
        let mut events = vec![];
        for block in text(s, "raw").split("\n\n").filter(|b| !b.is_empty() && !b.starts_with(':')) {
            let field = |name: &str| block.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(": "));
            let mut e = json!({"event": field("event"), "data": serde_json::from_str::<Value>(field("data").unwrap()).unwrap()});
            if let Some(id) = field("id") {
                e["id"] = json!(id);
            }
            seen.insert(field("event").unwrap().to_string());
            events.push(e);
        }
        assert_eq!(events[0]["event"], "hello", "{}", s["name"]);
        assert_eq!(json!(events), s["events"], "{}", s["name"]);
    }
    assert!(seen.remove("from_the_future"));
    assert_eq!(seen, documented);
}

#[test]
fn pushes_fit_and_can_be_taken_back() {
    let categories = section("## Push notifications");
    for p in list(&fixture!("pushes.json")) {
        let (name, tb) = (text(p, "name"), &p["payload"]["tb"]);
        assert!(p["payload"].to_string().len() <= 4096, "{name}");
        if tb.get("withdraw").is_some() {
            assert_eq!(p["headers"]["apns-push-type"], "background", "{name}");
            continue;
        }
        assert_eq!(p["headers"]["apns-collapse-id"], tb["key"], "{name}");
        let aps = &p["payload"]["aps"];
        assert_eq!(aps["mutable-content"], 1, "{name}");
        assert_eq!(aps["alert"].get("subtitle").unwrap_or(&Value::Null), &tb["project"], "{name}");
        assert_eq!(tb["what"] == "plan", tb.get("plan").is_some(), "{name}");
        assert!((1..=64).contains(&text(tb, "key").len()), "{name}");
        let category = text(&p["payload"]["aps"], "category");
        let (stem, buttons) = category.rsplit_once('.').unwrap();
        match buttons.parse::<usize>() {
            Ok(n) => {
                assert!(categories.contains(&format!("`{stem}.1`, `.2`, `.3`")), "{name}");
                assert_eq!(list(&tb["ask"]["options"]).len(), n, "{name}");
                assert_eq!(tb["ask"]["picker"] == true, stem == "tb.pick", "{name}");
            }
            Err(_) => assert!(categories.contains(&format!("`{category}`")), "{name}"),
        }
    }
}

#[test]
fn every_error_code_is_explained_and_has_an_answer() {
    let documented: BTreeSet<String> = section("## Errors")
        .lines()
        .filter(|l| l.starts_with("| 4") || l.starts_with("| 5"))
        .map(|l| l.split('`').nth(1).unwrap().to_string())
        .collect();
    let answers = fixture!("errors.json");
    let have: BTreeSet<String> = list(&answers).iter().map(|e| text(&e["answer"], "code").to_string()).collect();
    assert_eq!(have, documented);
    for c in list(&fixture!("signing.json")["cases"]).iter().filter(|c| c["status"] != 200) {
        assert!(list(&answers).iter().any(|e| e["status"] == c["status"] && e["answer"]["code"] == c["code"]), "{}", c["name"]);
    }
}
