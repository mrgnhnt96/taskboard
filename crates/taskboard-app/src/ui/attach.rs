//! Pictures and files that go with a reply to a Needs you item: the one control every reply box
//! uses, on Needs you and in the task panel.
//!
//! A box is known by its draft key (`home:task:T9`, `answer:T9`), and its files are kept here under
//! it as paths, as typed drafts are. [`zone`] makes a box take files dropped or pasted on it, [`bar`]
//! draws its files and the Attach button, and [`going`] puts them in the reply's body as `files`. The
//! board copies them when the reply arrives; until then they stay the owner's own.
use crate::app::MainWindow;
use crate::theme::{Theme, radius, space, text as size};
use crate::ui::a11y::Node as _;
use crate::ui::kit;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most files that go with one reply, and the largest one: the board's own limits
/// (docs/API.md, "Files with the owner's reply").
const MOST: usize = 10;
const LARGEST: u64 = 50 * 1024 * 1024;

/// Approve with notes, with files on the box: the board takes none with an approval.
pub const ONLY_CHANGES: &str = "Files only go with Request changes.";

/// What draws as a small picture; anything else is only its name.
const PICTURES: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "bmp"];

thread_local! {
    /// Each box's files, by its key, in the order they were added.
    static FILES: RefCell<HashMap<String, Vec<String>>> = RefCell::new(HashMap::new());
}

/// The files on box `key`.
pub fn files(key: &str) -> Vec<String> {
    FILES.with(|f| f.borrow().get(key).cloned().unwrap_or_default())
}

pub fn has(key: &str) -> bool {
    FILES.with(|f| f.borrow().contains_key(key))
}

/// Every box's files, for a restart to update to keep.
pub fn drafts() -> BTreeMap<String, Vec<String>> {
    FILES.with(|f| f.borrow().iter().map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Back after a restart.
pub fn restore_drafts(kept: impl IntoIterator<Item = (String, Vec<String>)>) {
    FILES.with(|f| f.borrow_mut().extend(kept.into_iter().filter(|(_, v)| !v.is_empty())));
}

/// A box's files on their way with its reply.
pub struct Going {
    key: String,
    files: Vec<String>,
}

/// Box `key`'s files as they are now, to send. They stay on the box until [`Going::sent`].
pub fn going(key: &str) -> Going {
    Going { key: key.to_string(), files: files(key) }
}

impl Going {
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The reply's `body` with the files; as it was when there are none.
    pub fn on(&self, mut body: Value) -> Value {
        if !self.files.is_empty() {
            body["files"] = json!(self.files);
        }
        body
    }

    /// The board has them: off the box, but for any added since.
    pub fn sent(self) {
        self.files.iter().for_each(|f| take(&self.key, f));
    }
}

/// Takes `file` off box `key`, and deletes it if it was a pasted picture.
fn take(key: &str, file: &str) {
    FILES.with(|f| {
        let mut f = f.borrow_mut();
        let Some(all) = f.get_mut(key) else { return };
        all.retain(|x| x != file);
        if all.is_empty() {
            f.remove(key);
        }
    });
    if let Some(dir) = Path::new(file).parent().filter(|d| d.parent() == Some(&pasted_dir())) {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned())
}

/// Why the file at `path` can't go with a reply, in the board's words.
fn refused(path: &str) -> Option<String> {
    let name = name(path);
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(format!("{name} isn't there any more.")),
        Err(_) => Some(format!("{name} can't be read.")),
        Ok(f) if f.is_dir() => Some(format!("{name} is a folder. Only files go with a reply.")),
        Ok(f) if f.len() > LARGEST => Some(format!("{name} is too big. A file can be up to 50 MB.")),
        Ok(_) => None,
    }
}

/// Puts `paths` on box `key`, each once. What can't go is left off, and the sentences say why.
fn put(key: &str, paths: &[PathBuf]) -> Vec<String> {
    let (mut all, mut why) = (files(key), Vec::new());
    for p in paths {
        let path = p.to_string_lossy().into_owned();
        if all.contains(&path) {
            continue;
        }
        if let Some(no) = refused(&path) {
            why.push(no);
        } else if all.len() == MOST {
            why.push(format!("Up to {MOST} files go with one item."));
            break;
        } else {
            all.push(path);
        }
    }
    if !all.is_empty() {
        FILES.with(|f| f.borrow_mut().insert(key.to_string(), all));
    }
    why
}

/// Adds `paths` to box `key`, and says so when one can't go.
pub fn add(m: &mut MainWindow, key: &str, paths: &[PathBuf], cx: &mut Context<MainWindow>) {
    let why = put(key, paths);
    if !why.is_empty() {
        m.toast(why.join(" "), true, cx);
    }
    redraw(m, cx);
}

/// A box's height changed: Needs you measures its rows again.
fn redraw(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    m.home.remeasure = true;
    cx.notify();
}

/// The Attach button: the system's file picker.
fn pick(key: String, cx: &mut Context<MainWindow>) {
    let picked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some("Attach".into()) });
    cx.spawn(async move |this, cx| {
        let picked = picked.await;
        let _ = this.update(cx, |m, cx| match picked {
            Ok(Ok(Some(paths))) => add(m, &key, &paths, cx),
            Ok(Err(e)) => m.toast(format!("Couldn’t open the file picker: {e}"), true, cx),
            // Closed without picking.
            _ => {}
        });
    })
    .detach();
}

// ------------------------------------------------------------------ paste

/// Where pasted pictures are kept until they're sent, each in a folder of its own.
fn pasted_dir() -> PathBuf {
    std::env::temp_dir().join("taskboard-pasted")
}

fn save_picture(name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let dir = pasted_dir().join(at.to_string());
    let mut make = std::fs::DirBuilder::new();
    make.recursive(true);
    // Only the owner's: a temporary folder can be everyone's on Linux.
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(&dir)?;
    let path = dir.join(name);
    std::fs::write(&path, bytes)?;
    Ok(path)
}

/// Whether `ev` is the paste shortcut.
pub fn is_paste(ev: &KeyDownEvent) -> bool {
    ev.keystroke.key == "v" && ev.keystroke.modifiers.secondary()
}

/// Puts the clipboard's files or picture on box `key`. False when it holds neither, so its text
/// pastes as ever.
pub fn paste(m: &mut MainWindow, key: &str, cx: &mut Context<MainWindow>) -> bool {
    let Some(clip) = cx.read_from_clipboard() else { return false };
    let copied: Vec<PathBuf> = clip.entries().iter().filter_map(|e| if let ClipboardEntry::ExternalPaths(p) = e { Some(p.paths()) } else { None }).flatten().cloned().collect();
    if !copied.is_empty() {
        add(m, key, &copied, cx);
        return true;
    }
    // A cell or a formatted word can be copied as its text and a picture of it: the text is meant.
    if clip.entries().iter().any(|e| matches!(e, ClipboardEntry::String(s) if !s.text().is_empty())) {
        return false;
    }
    let Some(picture) = clip.entries().iter().find_map(|e| if let ClipboardEntry::Image(i) = e { Some(i) } else { None }) else { return false };
    let ext = picture.format.extension();
    let on = files(key);
    let name = (1..).map(|n| if n == 1 { format!("Pasted image.{ext}") } else { format!("Pasted image {n}.{ext}") }).find(|n| !on.iter().any(|f| name(f) == *n));
    match save_picture(&name.unwrap_or_default(), &picture.bytes) {
        Ok(path) => {
            add(m, key, std::slice::from_ref(&path), cx);
            let path = path.to_string_lossy();
            // One too many, or too big: nothing holds it.
            if !files(key).iter().any(|f| *f == path) {
                take(key, &path);
            }
        }
        Err(e) => m.toast(format!("Couldn’t keep the pasted picture: {e}"), true, cx),
    }
    true
}

// ------------------------------------------------------------------ drawing

/// `d`, a reply box and what's around it, taking files dropped on it or pasted in it.
pub fn zone<E: InteractiveElement>(d: E, t: &Theme, key: &str, cx: &mut Context<MainWindow>) -> E {
    let over = t.accent_soft;
    let (dropped, pasted) = (key.to_string(), key.to_string());
    d.drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(over))
        .on_drop(cx.listener(move |m, p: &ExternalPaths, _, cx| {
            cx.stop_propagation();
            add(m, &dropped, p.paths(), cx);
        }))
        // Ahead of the text field, which takes every paste.
        .capture_key_down(cx.listener(move |m, ev: &KeyDownEvent, _, cx| {
            if is_paste(ev) && paste(m, &pasted, cx) {
                cx.stop_propagation();
            }
        }))
}

/// Box `key`'s files, each with a way to take it off, then Attach.
pub fn bar(t: &Theme, key: &str, cx: &mut Context<MainWindow>) -> Div {
    let id = |part: &str| SharedString::from(format!("attach-{part}-{key}"));
    let chips: Vec<_> = files(key).into_iter().enumerate().map(|(n, f)| chip(t, key, n, f, cx)).collect();
    let k = key.to_string();
    let attach = kit::btn_small(t, id("pick"), "Attach").debug_selector(|| "attach.pick".into()).on_click(cx.listener(move |_, _, _, cx| {
        cx.stop_propagation();
        pick(k.clone(), cx);
    }));
    div()
        // The pictures are let go with the bar, not held for as long as the app runs.
        .image_cache(retain_all(id("pictures")))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(space::S2))
        .children(chips)
        .child(attach)
}

fn chip(t: &Theme, key: &str, n: usize, file: String, cx: &mut Context<MainWindow>) -> Div {
    let id = |part: &str| SharedString::from(format!("attach-{part}-{key}-{n}"));
    let said = name(&file);
    let picture = Path::new(&file).extension().is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)));
    let thumb = picture.then(|| div().flex_none().size(px(24.)).rounded(px(radius::INNER)).overflow_hidden().child(img(PathBuf::from(&file)).size_full().object_fit(ObjectFit::Cover)));
    let (k, hover) = (key.to_string(), t.hover_overlay);
    let remove = crate::ui::focus::stop(t, div().id(id("remove")))
        .node(Role::Button, format!("Remove {said}"))
        .debug_selector(move || format!("attach.remove.{n}"))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(20.))
        .rounded(px(radius::INNER))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .on_click(cx.listener(move |m, _, _, cx| {
            cx.stop_propagation();
            take(&k, &file);
            redraw(m, cx);
        }))
        .child(kit::glyph(kit::Glyph::X, 12., t.muted));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(space::S1))
        .h(px(32.))
        .pl(px(if picture { 4. } else { space::S2 }))
        .pr(px(space::S1))
        .rounded(px(radius::CONTROL))
        .border_1()
        .border_color(t.border_2)
        .bg(t.card)
        .text_size(px(size::META))
        .text_color(t.text)
        .children(thumb)
        .child(div().max_w(px(200.)).truncate().child(kit::clipped(id("name"), said)))
        .child(remove)
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// Files to attach, in a folder of their own that goes when this does.
    pub struct Folder(PathBuf);

    impl Folder {
        pub fn new() -> Folder {
            static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("taskboard-attach-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        pub fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, name).unwrap();
            path
        }

        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Puts a new file `name` on box `key`, and gives its path.
    pub fn attached(dir: &Folder, key: &str, name: &str) -> String {
        let path = dir.file(name);
        assert_eq!(put(key, std::slice::from_ref(&path)), Vec::<String>::new());
        path.to_string_lossy().into_owned()
    }

    /// A screenshot on the clipboard.
    pub fn screenshot() -> ClipboardItem {
        ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, b"png".to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::parity::window;
    // Beats the glob's `gpui_kit::test`.
    use ::core::prelude::v1::test;

    fn names(key: &str) -> Vec<String> {
        files(key).iter().map(|f| name(f)).collect()
    }

    #[test]
    fn what_cant_go_is_left_off_and_says_why() {
        let dir = Folder::new();
        let big = dir.file("Demo.mov");
        std::fs::File::options().write(true).open(&big).unwrap().set_len(LARGEST + 1).unwrap();
        let folder = dir.path().join("Shots");
        std::fs::create_dir(&folder).unwrap();
        let good = dir.file("Notes.pdf");
        let why = put("answer:T1", &[big.clone(), folder, dir.path().join("Gone.txt"), good.clone(), good]);
        assert_eq!(
            why,
            ["Demo.mov is too big. A file can be up to 50 MB.", "Shots is a folder. Only files go with a reply.", "Gone.txt isn't there any more."]
        );
        assert_eq!(names("answer:T1"), ["Notes.pdf"], "the good one stays, once");
        std::fs::File::options().write(true).open(&big).unwrap().set_len(LARGEST).unwrap();
        assert_eq!(put("answer:T1", &[big]), Vec::<String>::new(), "50 MB itself goes");
    }

    #[test]
    fn an_eleventh_file_says_so() {
        let dir = Folder::new();
        let all: Vec<PathBuf> = (1..=11).map(|n| dir.file(&format!("{n}.txt"))).collect();
        assert_eq!(put("answer:T2", &all), ["Up to 10 files go with one item."]);
        assert_eq!(files("answer:T2").len(), 10);
        assert_eq!(put("answer:T2", &all[..1]), Vec::<String>::new(), "one already on it isn't one more");
    }

    #[test]
    fn a_reply_with_no_files_is_as_it_was_and_only_what_was_sent_leaves_the_box() {
        assert_eq!(going("answer:T3").on(json!({"text": "Yes"})), json!({"text": "Yes"}));
        let dir = Folder::new();
        let first = attached(&dir, "answer:T3", "a.txt");
        let sent = going("answer:T3");
        assert_eq!(sent.on(json!({"text": "Yes"})), json!({"text": "Yes", "files": [first]}));
        let later = attached(&dir, "answer:T3", "b.txt");
        sent.sent();
        assert_eq!(files("answer:T3"), [later]);
        assert!(Path::new(&first).exists(), "the owner's own file is left alone");
    }

    #[gpui_kit::test]
    fn a_pasted_screenshot_is_kept_as_a_file_until_its_taken_off(cx: &mut gpui_kit::TestAppContext) {
        let (w, _) = window(cx);
        let paste_it = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, cx| paste(m, "answer:T4", cx)).unwrap();
        cx.write_to_clipboard(screenshot());
        assert!(paste_it(cx) && paste_it(cx));
        assert_eq!(names("answer:T4"), ["Pasted image.png", "Pasted image 2.png"]);
        let kept = files("answer:T4");
        assert_eq!(std::fs::read(&kept[0]).unwrap(), b"png");
        kept.iter().for_each(|f| take("answer:T4", f));
        assert!(kept.iter().all(|f| !Path::new(f).exists()), "its file goes with it");
        assert!(!has("answer:T4"));
    }

    #[gpui_kit::test]
    fn pasted_text_is_left_to_the_box_and_copied_files_go_on_it(cx: &mut gpui_kit::TestAppContext) {
        let (w, _) = window(cx);
        let dir = Folder::new();
        let path = dir.file("Report.pdf");
        let paste_it = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, cx| paste(m, "answer:T5", cx)).unwrap();
        cx.write_to_clipboard(ClipboardItem::new_string("plain words".into()));
        assert!(!paste_it(cx));
        let mut cell = ClipboardItem::new_string("42".into());
        cell.entries.extend(screenshot().entries);
        cx.write_to_clipboard(cell);
        assert!(!paste_it(cx), "text with a picture of it is text");
        assert!(!has("answer:T5"));
        let copied = ClipboardEntry::ExternalPaths(ExternalPaths([path].into_iter().collect()));
        cx.write_to_clipboard(ClipboardItem { entries: vec![copied, ClipboardEntry::String(ClipboardString::new("Report.pdf".into()))] });
        assert!(paste_it(cx));
        assert_eq!(names("answer:T5"), ["Report.pdf"]);
    }
}
