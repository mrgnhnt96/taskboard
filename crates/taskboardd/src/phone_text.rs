//! Text as a phone gets it: long fields cut, with the rest a page away, and nothing that only makes sense
//! in a terminal.

use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

use crate::util::SEPARATORS;

/// A field longer than this is cut, and named in `cut`.
pub const FIELD: usize = 4_000;
/// The most `/phone/text` gives at once.
pub const PAGE: usize = 20_000;

/// Sets `row`'s `field` to `text`, cut to what an answer holds.
pub fn cut(row: &mut Value, field: &str, text: &str) {
    let mut end = text.char_indices().skip(FIELD).map(|(i, _)| i);
    match end.next() {
        None => row[field] = json!(text),
        Some(i) => {
            row[field] = json!(text[..i]);
            match row["cut"].as_array_mut() {
                Some(c) => c.push(json!(field)),
                None => row["cut"] = json!([field]),
            }
        }
    }
}

/// `text` from its character `from` on, and where the next page starts.
pub fn page(text: &str, from: usize) -> (String, Option<usize>) {
    let some: String = text.chars().skip(from).take(PAGE).collect();
    let more = text.chars().nth(from.saturating_add(PAGE)).is_some();
    (some, more.then_some(from + PAGE))
}

static COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`tb [^`]*`|\btb (task|goal|start|stop|take|release|resume|idea|pr|design|jobs?|hours|set|handled|answer|usage|lane|submit|done)\b").unwrap());

/// `text` without the sentences that tell the reader to run a `tb` command: a phone has no terminal.
pub fn no_commands(text: &str) -> String {
    if !COMMAND.is_match(text) {
        return text.to_string();
    }
    let lines = text.lines().map(|line| sentences(line).into_iter().filter(|s| !COMMAND.is_match(s)).collect::<String>().trim_end().to_string());
    lines.collect::<Vec<_>>().join("\n").trim().to_string()
}

/// `text` as `no_commands` leaves it. When that takes every word, what it says before the command, so the
/// phone never opens a blank page.
pub fn told(text: &str) -> String {
    let kept = no_commands(text);
    if !kept.trim().is_empty() || text.trim().is_empty() {
        return kept;
    }
    let before = COMMAND.find(text).map_or("", |c| &text[..c.start()]);
    let said = [": ", "; "].iter().filter_map(|end| before.rfind(end)).max().map_or("", |i| before[..i].trim());
    // "T4: tb …" says nothing before its command but which task it's about.
    if said.contains(' ') { format!("{said}.") } else { ON_THE_MAC.to_string() }
}

const ON_THE_MAC: &str = if cfg!(windows) {
    "It needs a look on your PC."
} else if cfg!(target_os = "linux") {
    "It needs a look on your computer."
} else {
    "It needs a look on your Mac."
};

static PATH: LazyLock<Regex> = LazyLock::new(|| {
    let unix = r#"(^|[\s`'"(])(?:~|/(?:Users|home|private|tmp|var|opt|Applications|Volumes|Library))/[^\s`'"),;:]*"#;
    // A drive's too, as Windows (`C:\…`) and Git Bash (`/c/…`) write them.
    let windows = r#"(^|[\s`'"(])(?:~[/\\]|[A-Za-z]:[/\\]|/(?:[a-z]|Users|home|private|tmp|var|opt|Applications|Volumes|Library)/)[^\s`'"),;:]*"#;
    Regex::new(if cfg!(windows) { windows } else { unix }).unwrap()
});

/// `text` with each path on this Mac's disk cut to its last part.
pub fn no_paths(text: &str) -> String {
    let last = |c: &regex::Captures| {
        let end = if c[0].ends_with('.') { "." } else { "" };
        format!("{}{}{end}", &c[1], c[0].trim_end_matches(|c| c == '.' || SEPARATORS.contains(&c)).rsplit(SEPARATORS).next().unwrap_or(""))
    };
    PATH.replace_all(text, last).into_owned()
}

/// A line's sentences, each with the space after it.
fn sentences(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut ticked) = (vec![], 0, false);
    let bytes = line.as_bytes();
    for (i, b) in line.bytes().enumerate() {
        ticked ^= b == b'`';
        if !ticked && b == b' ' && i > 0 && matches!(bytes[i - 1], b'.' | b'!' | b'?') {
            out.push(&line[from..=i]);
            from = i + 1;
        }
    }
    out.push(&line[from..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_field_is_cut_by_characters_and_the_rest_is_a_page_away() {
        let long = "é".repeat(FIELD + 5);
        let mut row = json!({"cut": []});
        cut(&mut row, "text", &long);
        assert_eq!(row["text"].as_str().unwrap().chars().count(), FIELD);
        assert_eq!(row["cut"], json!(["text"]));
        assert_eq!(page(&long, FIELD), ("é".repeat(5), None));
        assert_eq!(page(&"a".repeat(PAGE + 1), 0).1, Some(PAGE));
        assert_eq!(page(&"a".repeat(PAGE), 0).1, None);
        assert_eq!(page("abc", 9), (String::new(), None));
        cut(&mut row, "title", "short");
        assert_eq!((row["title"].as_str(), row["cut"].as_array().unwrap().len()), (Some("short"), 1));
    }

    #[test]
    fn a_path_on_the_disk_is_only_its_last_part() {
        assert_eq!(no_paths("Wrote /Users/sam/dev/app/notes.md. Then ~/x/y, and a/b."), "Wrote notes.md. Then y, and a/b.");
        assert_eq!(no_paths("See https://example.com/home/page"), "See https://example.com/home/page");
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_path_is_only_its_last_part() {
        assert_eq!(no_paths(r"Wrote C:\Users\sam\app\notes.md. Then C:/x/y, and /c/Users/sam/z."), "Wrote notes.md. Then y, and z.");
    }

    #[test]
    fn a_phone_is_never_told_to_run_a_command() {
        assert_eq!(no_commands("It's done already. Reopen it with `tb task set T4 --status queued`. Then wait."), "It's done already. Then wait.");
        assert_eq!(no_commands("Run tb start T4 first."), "");
        assert_eq!(no_commands("Uses 3 tb of disk. Fine."), "Uses 3 tb of disk. Fine.");
    }

    #[test]
    fn words_that_all_name_a_command_still_say_what_happened() {
        assert_eq!(
            told("T4 couldn't be handed in after its design was approved: feat isn't pushed: git push -u origin feat, then run tb submit again."),
            "T4 couldn't be handed in after its design was approved: feat isn't pushed."
        );
        assert_eq!(told("It failed: `tb submit` was refused"), "It failed.");
        for nothing_before in ["T4: tb submit was turned back after its design was approved: feat isn't pushed", "Run tb start T4 first."] {
            assert_eq!(told(nothing_before), ON_THE_MAC);
        }
        assert_eq!(told("It's done already. Reopen it with `tb task set T4 --status queued`."), "It's done already.");
        assert_eq!((told("Main is broken."), told("")), ("Main is broken.".into(), String::new()));
    }
}
