//! The goal page's Bits section. Read-only like the rest of the app: a bit's create link opens;
//! adding and changing bits go through `tb bit`.
use super::*;

/// One bit in the aside: its name, and what it needs (made, a create link, or local).
#[derive(Debug, PartialEq)]
pub struct BitRow {
    pub name: String,
    /// "Created", "Not created" or "Local, not in Flagsmith".
    pub state: String,
    /// up, warn or muted.
    pub tone: &'static str,
    /// "Create in Flagsmith" and its link, for a backend bit not made yet.
    pub create: Option<(String, String)>,
    /// Its note (what the flag is for).
    pub note: Option<String>,
    pub uses: String,
}

pub fn bit_rows(g: &Value) -> Vec<BitRow> {
    let tool = s(&g["bits"], "tool").to_string();
    arr(&g["bits"], "list")
        .iter()
        .map(|x| {
            let local = s(x, "kind") == "local";
            let made = b(x, "made");
            let (state, tone) = if local {
                (format!("Local, not in {tool}"), "muted")
            } else if made {
                ("Created".to_string(), "up")
            } else {
                ("Not created".to_string(), "warn")
            };
            let uses: Vec<&str> = ["tasks", "goals"].iter().flat_map(|k| arr(x, k).iter().filter_map(|v| v.as_str())).collect();
            BitRow {
                name: s(x, "name").to_string(),
                state,
                tone,
                create: (!local && !made).then(|| fmt::opt_s(x, "create_url").map(|u| (format!("Create in {tool}"), u.to_string()))).flatten(),
                note: fmt::opt_s(x, "note").map(str::to_string),
                uses: uses.join(", "),
            }
        })
        .collect()
}

/// "1 of 3 created" (backend bits).
pub fn bits_summary(g: &Value) -> Option<String> {
    let n = i(&g["bits"], "backend");
    (n > 0).then(|| format!("{} of {n} created", i(&g["bits"], "made")))
}

pub fn bits_aside(t: &Theme, g: &Value) -> Option<Div> {
    let rows = bit_rows(g);
    if rows.is_empty() {
        return None;
    }
    let mut list = div().flex().flex_col().gap(px(10.)).text_size(px(13.));
    for (ix, x) in rows.into_iter().enumerate() {
        let fg = match x.tone {
            "up" => t.up_fg,
            "warn" => t.warn_fg,
            _ => t.muted,
        };
        let mut row = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().truncate().font_family(t.mono_font.clone()).text_size(px(12.)).child(format!("⚑ {}", x.name)))
                    .when_some(x.create.clone(), |d, (label, url)| d.child(kit::link(t, SharedString::from(format!("bit-create-{ix}")), label).text_size(px(12.)).on_click(move |_, _, cx| cx.open_url(&url)))),
            )
            .child(div().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(fg).child(if x.uses.is_empty() { x.state.clone() } else { format!("{} · {}", x.state, x.uses) }));
        if let Some(note) = x.note.clone() {
            row = row.child(div().text_size(px(12.)).text_color(t.muted).child(note));
        }
        list = list.child(row);
    }
    Some(side(t, "Bits", bits_summary(g), list))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn rows_say_what_each_bit_needs() {
        let g = json!({
            "tasks": [{"ref": "T4"}],
            "bits": {"tool": "Flagsmith", "backend": 2, "made": 1, "list": [
                {"name": "beta-banner", "kind": "local", "made": false, "tasks": ["T4"], "goals": []},
                {"name": "newCheckout", "kind": "backend", "made": false, "note": "Gate the new checkout","create_url": "https://f.example/new?key=newCheckout", "tasks": ["T4"], "goals": ["G1"]},
                {"name": "oldCheckout", "kind": "backend", "made": true, "create_url": null, "tasks": [], "goals": []}]},
        });
        let b = bit_rows(&g);
        assert_eq!((b[0].state.as_str(), b[0].create.clone()), ("Local, not in Flagsmith", None));
        assert_eq!(b[1].note.as_deref(), Some("Gate the new checkout"));
        assert_eq!(b[0].note, None);
        assert_eq!(b[1].create, Some(("Create in Flagsmith".into(), "https://f.example/new?key=newCheckout".into())));
        assert_eq!((b[1].state.as_str(), b[1].uses.as_str()), ("Not created", "T4, G1"));
        assert_eq!((b[2].state.as_str(), b[2].tone), ("Created", "up"));
        assert_eq!(bits_summary(&g).as_deref(), Some("1 of 2 created"));
    }

    #[::core::prelude::v1::test]
    fn a_stopped_goal_and_one_waiting_on_bits_wait_on_you() {
        let g = json!({"tasks": [{"status": "done"}, {"status": "queued"}], "stopped": "Wave 1 is done. Review it, then continue"});
        assert_eq!(goal_state(&g), ("Waiting on you".to_string(), "warn"));
        // Stopped by a failed wave, with a task taken by hand still working: stopped comes first.
        let g = json!({"tasks": [{"status": "working"}, {"status": "queued"}], "stopped": "Wave 1 stopped: T2 failed"});
        assert_eq!(goal_state(&g), ("Waiting on you".to_string(), "warn"));
        let g = json!({"tasks": [{"status": "done"}], "bits_waiting": 1});
        assert_eq!(goal_state(&g), ("Waiting on 1 bit".to_string(), "warn"));
    }
}

