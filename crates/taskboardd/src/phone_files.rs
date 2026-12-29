//! Pictures and files a phone sends with new work (docs/PHONE-API.md, "Sending files").
//!
//! A file comes first, on its own, and the request that makes the task, plan, idea or backlog item then
//! names it. So nothing starts before every file is here, and one no request named goes after an hour.
//! While it arrives it's a `part-…` file, which goes when the send stops. Once named it's an attachment
//! like any other, by its path on this Mac, so the agent that plans or does the work can open it.
//!
//! What the Mac app sends with a reply is copied here and kept the same way (`from_mac`).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::board::{self, OWNER};
use crate::phone_guard::broke;
use crate::phone_sign::Code;
use crate::util::*;
use crate::{fields, p};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS phone_files (
  id       INTEGER PRIMARY KEY AUTOINCREMENT,
  phone    TEXT NOT NULL,
  request  TEXT NOT NULL,             -- the request that sent it: sent again, it's the same file
  name     TEXT NOT NULL,
  bytes    INTEGER NOT NULL,
  sha256   TEXT NOT NULL,
  path     TEXT NOT NULL,
  at       TEXT NOT NULL,
  taken_at TEXT,                      -- when new work named it
  UNIQUE(phone, request)
);
";

/// The biggest file a phone sends or gets.
pub const MAX: u64 = 50 * 1024 * 1024;
/// The most files one item takes from a phone.
pub const MOST: usize = 10;
/// How long a file waits for the request that names it.
const WAITS: f64 = 3600.0;
/// How long a file stays once nothing has it any more.
const STAYS: f64 = 24.0 * 3600.0;
const SWEEP_EVERY: f64 = 300.0;
/// A name's longest, in bytes: file systems take 255.
const NAME: usize = 200;
/// Whose the copies of the Mac app's files are, where a phone's have its id (`ph_…`).
pub const MAC: &str = "mac";
/// What a phone hears when a file it names was cleared up.
pub const GONE: &str = "A file isn't on the Mac any more. Send it again.";

type Fields = Map<String, Value>;
type Answer<T> = std::result::Result<T, Code>;

fn home(app: &App) -> PathBuf {
    app.cfg.data.join("phone-files")
}

// ------------------------------------------------------------------ arriving

/// A file on its way in. It's gone when this is dropped, unless `keep` took it.
pub struct Part {
    file: std::fs::File,
    path: PathBuf,
    hash: Sha256,
    bytes: u64,
}

impl Part {
    pub fn new(app: &App) -> std::io::Result<Part> {
        let dir = home(app);
        std::fs::create_dir_all(&dir)?;
        static N: AtomicU32 = AtomicU32::new(0);
        let path = dir.join(format!("part-{}-{}", crate::phone_guard::now_ms(), N.fetch_add(1, Ordering::Relaxed)));
        Ok(Part { file: std::fs::File::create_new(&path)?, path, hash: Sha256::new(), bytes: 0 })
    }

    pub fn add(&mut self, some: &[u8]) -> Answer<()> {
        self.bytes += some.len() as u64;
        if self.bytes > MAX {
            return Err(Code::TooBig);
        }
        self.hash.update(some);
        self.file.write_all(some).map_err(|_| Code::Failed)
    }

    fn sum(&self) -> String {
        self.hash.clone().finalize().iter().map(|b| format!("{b:02x}")).collect()
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The file that `f`'s request sent before, when it did.
pub fn before(app: &App, phone: &str, f: &Fields) -> Answer<Option<Value>> {
    let said = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
    let row = app.db.q1("SELECT * FROM phone_files WHERE phone = ? AND request = ?", p![phone, said("request_id").to_ascii_lowercase()]);
    match row.map_err(|e| broke(app, e))? {
        None => Ok(None),
        Some(r) if r.st("sha256") == said("sha256") && r.st("name") == clean_name(said("name")) => Ok(Some(shape(&r))),
        Some(_) => Err(Code::RequestIdReused),
    }
}

fn shape(r: &Row) -> Value {
    json!({"ok": true, "file": {"id": r.id(), "name": r.v("name"), "bytes": r.v("bytes")}})
}

/// Keeps a file that has arrived, once it's what the request said it is.
pub fn keep(app: &App, phone: &str, f: &Fields, part: Part) -> Answer<Value> {
    let said = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
    let sum = part.sum();
    if sum != said("sha256") {
        return Err(Code::BadRequest("The file didn't arrive whole. Send it again.".into()));
    }
    let kept = file_away(app, |folders| {
        // It may have been removed while the file came in.
        if crate::phones::find(app, phone)?.is_none() {
            return Ok(false);
        }
        // None: the same request, sent twice at once. The first is the answer.
        record(app, phone, &said("request_id").to_ascii_lowercase(), said("name"), &part, &sum, folders)?;
        Ok(true)
    });
    match kept {
        Ok(true) => before(app, phone, f)?.ok_or(Code::Failed),
        Ok(false) => Err(Code::Unpaired),
        Err(e) => Err(broke(app, e)),
    }
}

/// Runs `f`, which records files, in a transaction. When it fails, the folders it made go.
fn file_away<T>(app: &App, f: impl FnOnce(&mut Vec<PathBuf>) -> Result<T>) -> Result<T> {
    let mut folders = vec![];
    let made = app.db.tx(|| f(&mut folders));
    if made.is_err() {
        for dir in folders {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    made
}

/// Records a whole file as `whose` and moves it to a folder of its own, which `folders` gets. Its id, or
/// None when `request` sent one before.
fn record(app: &App, whose: &str, request: &str, name: &str, part: &Part, sum: &str, folders: &mut Vec<PathBuf>) -> Result<Option<i64>> {
    let name = clean_name(name);
    let row = p![whose, request, name, part.bytes as i64, sum, "", now_iso()];
    if app.db.changed("INSERT OR IGNORE INTO phone_files(phone, request, name, bytes, sha256, path, at) VALUES(?, ?, ?, ?, ?, ?, ?)", row)? == 0 {
        return Ok(None);
    }
    let id = app.db.q1("SELECT id FROM phone_files WHERE phone = ? AND request = ?", p![whose, request])?.map_or(0, |r| r.id());
    let dir = home(app).join(id.to_string());
    let path = dir.join(&name);
    folders.push(dir.clone());
    let moved = std::fs::create_dir_all(&dir).and_then(|_| std::fs::rename(&part.path, &path));
    moved.map_err(|e| ApiError::new(500, format!("Keeping {name} failed: {e}")))?;
    app.db.update("phone_files", &json!(id), fields!["path" => path.to_string_lossy()])?;
    Ok(Some(id))
}

/// Copies files on this Mac, by their full paths, and gives back the copies' ids: all of them, or an
/// error and no copies. Whoever asks can read any file with this, so only the owner's app may
/// (`reply_files::Named`).
pub fn from_mac(app: &App, paths: &[String]) -> Result<Vec<i64>> {
    if paths.len() > MOST {
        return err(400, too_many());
    }
    let parts = paths.iter().map(|p| copy_in(app, p).map(|part| (p, part))).collect::<Result<Vec<_>>>()?;
    file_away(app, |folders| {
        let mut ids = vec![];
        for (path, part) in &parts {
            ids.extend(record(app, MAC, &crate::phone_sign::fresh_id("mac_"), path, part, &part.sum(), folders)?);
        }
        Ok(ids)
    })
}

fn copy_in(app: &App, path: &str) -> Result<Part> {
    let from = Path::new(path);
    let name = from.file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    if !from.is_absolute() {
        return err(400, format!("{name} needs its full path."));
    }
    let unread = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => ApiError::new(400, format!("{name} isn't there any more.")),
        _ => ApiError::new(400, format!("{name} can't be read.")),
    };
    // Before it's opened: opening a pipe waits for whoever writes to it.
    let meta = std::fs::metadata(from).map_err(unread)?;
    if meta.is_dir() {
        return err(400, format!("{name} is a folder. Only files go with a reply."));
    }
    if !meta.is_file() {
        return err(400, format!("{name} isn't a file."));
    }
    let too_big = || ApiError::new(400, format!("{name} is too big. A file can be up to {} MB.", MAX / 1024 / 1024));
    if meta.len() > MAX {
        return Err(too_big());
    }
    let mut file = std::fs::File::open(from).map_err(unread)?;
    let failed = || ApiError::new(500, format!("{name} couldn't be copied."));
    let mut part = Part::new(app).map_err(|_| failed())?;
    let mut some = vec![0; 1024 * 1024];
    loop {
        match file.read(&mut some).map_err(unread)? {
            0 => return Ok(part),
            // It may have grown since.
            n => part.add(&some[..n]).map_err(|c| if matches!(c, Code::TooBig) { too_big() } else { failed() })?,
        }
    }
}

/// `name` as a file's name on this Mac: no folders, nothing hidden, and short enough to save.
fn clean_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    let plain: String = last.chars().map(|c| if c.is_control() || c == ':' { '-' } else { c }).collect();
    let plain = plain.trim().trim_start_matches('.').trim();
    if plain.is_empty() {
        return "file".into();
    }
    let (stem, ext) = match plain.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 20 => (stem, format!(".{ext}")),
        _ => (plain, String::new()),
    };
    let mut end = stem.len().min(NAME - ext.len());
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ext}", &stem[..end])
}

// ------------------------------------------------------------------ what has them

/// What a file is attached to.
#[derive(Debug, Clone, Copy)]
pub enum Of {
    Task(i64),
    Goal(i64),
    Idea(i64),
    Issue(i64),
    Plan(i64),
}

impl Of {
    fn column(self) -> (&'static str, i64) {
        match self {
            Of::Task(id) => ("task_id", id),
            Of::Goal(id) => ("goal_id", id),
            Of::Idea(id) => ("idea_id", id),
            Of::Issue(id) => ("issue_id", id),
            Of::Plan(id) => ("plan_id", id),
        }
    }
}

/// What `of` has attached, oldest first.
pub fn attached(app: &App, of: Of) -> Result<Vec<Row>> {
    let (column, id) = of.column();
    app.db.q(&format!("SELECT * FROM attachments WHERE {column} = ? AND removed_at IS NULL ORDER BY id"), p![id])
}

pub fn count(app: &App, of: Of) -> Result<i64> {
    let (column, id) = of.column();
    let n = app.db.q1(&format!("SELECT COUNT(*) AS n FROM attachments WHERE {column} = ? AND removed_at IS NULL"), p![id])?;
    Ok(n.map_or(0, |r| r.i0("n")))
}

/// The numbers in a request's list `name` of files; an error when one isn't a number.
pub fn ids(name: &str, list: &Value) -> Result<Vec<i64>> {
    let mut out: Vec<i64> = vec![];
    for id in list.as_array().into_iter().flatten() {
        let Some(id) = id.as_i64() else { return err(400, format!("\"{name}\" isn't right.")) };
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

fn add(app: &App, of: Of, title: &str, url: &str) -> Result<()> {
    insert(app, of, title, url)?;
    if let Of::Task(t) = of {
        board::bump_ctx(app, t)?;
    }
    Ok(())
}

/// Attaches a file without sending a task's terminal its handoff again, and gives back the attachment's id.
pub fn insert(app: &App, of: Of, title: &str, url: &str) -> Result<i64> {
    let (column, id) = of.column();
    let made = app.db.insert("attachments", fields![column => id, "kind" => "other", "title" => title, "url" => url, "added_by" => OWNER, "at" => now_iso()])?;
    if let Of::Task(t) = of {
        board::log_event(app, t, OWNER, "note", &format!("Attached {title}"))?;
    }
    Ok(made)
}

pub fn too_many() -> String {
    format!("Up to {MOST} files go with one item.")
}

fn room(app: &App, of: Of, more: usize) -> Result<()> {
    if more > 0 && count(app, of)? as usize + more > MOST {
        return err(400, too_many());
    }
    Ok(())
}

/// Takes file `id` that `phone` sent, so nothing else can have it.
pub fn take(app: &App, phone: &str, id: i64) -> Result<Row> {
    if app.db.changed("UPDATE phone_files SET taken_at = ? WHERE id = ? AND phone = ? AND taken_at IS NULL", p![now_iso(), id, phone])? == 0 {
        return err(409, GONE);
    }
    Ok(app.db.q1("SELECT * FROM phone_files WHERE id = ?", p![id])?.unwrap_or_default())
}

/// Attaches the files `phone` sent, by their ids, to `of`. Call it in the transaction that makes the
/// item, so there's no item without its files.
pub fn attach(app: &App, phone: &str, files: &Value, of: Of) -> Result<()> {
    let files = ids("files", files)?;
    room(app, of, files.len())?;
    for id in files {
        let row = take(app, phone, id)?;
        add(app, of, &row.st("name"), &row.st("path"))?;
    }
    Ok(())
}

/// Gives `to` the files that `from` has, and leaves them there too.
pub fn copy(app: &App, from: Of, to: Of) -> Result<()> {
    for a in attached(app, from)? {
        add(app, to, &a.st("title"), &a.st("url"))?;
    }
    Ok(())
}

/// Gives `to` attachments that a phone sent with something else, by the attachments' ids.
pub fn copy_ids(app: &App, list: &Value, to: Of) -> Result<()> {
    let list = ids("files", list)?;
    room(app, to, list.len())?;
    for id in list {
        let sent = "SELECT a.* FROM attachments a JOIN phone_files f ON f.path = a.url WHERE a.id = ? AND a.removed_at IS NULL";
        let Some(a) = app.db.q1(sent, p![id])? else { return err(409, GONE) };
        add(app, to, &a.st("title"), &a.st("url"))?;
    }
    Ok(())
}

/// Takes attachments off task `task`, by their ids.
pub fn detach(app: &App, list: &Value, task: i64) -> Result<()> {
    for id in ids("remove", list)? {
        let Some(a) = app.db.q1("SELECT * FROM attachments WHERE id = ? AND task_id = ?", p![id, task])? else {
            return err(404, "That attachment isn't there any more.");
        };
        if app.db.changed("UPDATE attachments SET removed_at = ? WHERE id = ? AND removed_at IS NULL", p![now_iso(), id])? > 0 {
            board::log_event(app, task, OWNER, "note", &format!("Removed the attachment {}", a.st("title")))?;
            board::bump_ctx(app, task)?;
        }
    }
    Ok(())
}

/// Removes a file that no item took: the owner stopped the send, or the reply it came with didn't go.
pub fn drop(app: &App, phone: &str, id: &str) -> Result<()> {
    let id: i64 = id.parse().map_err(|_| ApiError::new(404, "That file isn't there any more."))?;
    drop_id(app, phone, id)
}

pub fn drop_id(app: &App, phone: &str, id: i64) -> Result<()> {
    if app.db.changed("DELETE FROM phone_files WHERE id = ? AND phone = ? AND taken_at IS NULL", p![id, phone])? == 0 {
        return err(409, "Something has that file already.");
    }
    let _ = std::fs::remove_dir_all(home(app).join(id.to_string()));
    Ok(())
}

// ------------------------------------------------------------------ for the agent that plans

/// The files of `of` that are on this Mac, for an agent to read.
pub fn paths(app: &App, of: Of) -> Result<Vec<PathBuf>> {
    let all = attached(app, of)?;
    Ok(all.iter().map(|a| a.st("url")).filter(|u| is_full_path(u)).map(PathBuf::from).filter(|p| p.is_file()).collect())
}

/// The folders `files` are in: each file a phone sent has its own, so an agent given these sees no others.
pub fn folders(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = files.iter().filter_map(|f| f.parent()).map(Path::to_path_buf).collect();
    out.dedup();
    out
}

/// What the prompt of an agent that plans says about the files.
pub fn told(owner: &str, files: &[PathBuf]) -> Option<String> {
    listed(owner, " Whoever does the work gets them too, so refer to them by name.", files)
}

/// What an agent that gets the owner's reply hears about the files that came with it.
pub fn told_with_reply(owner: &str, files: &[PathBuf]) -> Option<String> {
    listed(owner, "", files)
}

fn listed(owner: &str, more: &str, files: &[PathBuf]) -> Option<String> {
    let list: Vec<String> = files.iter().map(|f| format!("- {}", f.display())).collect();
    (!list.is_empty()).then(|| format!("{owner} attached these. Open each one with Read first.{more}\n{}", list.join("\n")))
}

/// "2 pictures and 1 file".
pub fn counted(files: &[PathBuf]) -> String {
    let picture = |f: &&PathBuf| mime_guess::from_path(f).first().is_some_and(|m| m.type_() == "image");
    let pictures = files.iter().filter(picture).count();
    let say = |n: usize, one: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {one}s")),
    };
    [say(pictures, "picture"), say(files.len() - pictures, "file")].into_iter().flatten().collect::<Vec<_>>().join(" and ")
}

// ------------------------------------------------------------------ clearing up

/// The runner's turn: every few minutes, removes what no item has.
pub fn tick(app: &App) -> Result<()> {
    let now = now_ts();
    {
        let mut last = app.phone_files_swept.lock();
        if now - *last < SWEEP_EVERY {
            return Ok(());
        }
        *last = now;
    }
    sweep(app, now)
}

pub fn sweep(app: &App, now: f64) -> Result<()> {
    let dir = home(app);
    if !dir.is_dir() {
        return Ok(());
    }
    // A send that the board's own stop cut short: nothing is left to drop its part.
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let old = f.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|e| e.as_secs_f64() > WAITS));
        if old && f.file_name().to_string_lossy().starts_with("part-") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let day = iso(now - STAYS);
    let gone = app.db.tx(|| {
        // A plan's own are for planning it again; what it made has them too.
        app.db.x(
            "DELETE FROM attachments WHERE at < ? AND plan_id IN (SELECT id FROM goal_plans WHERE updated_at < ? AND (state = 'dropped'
               OR (task_id IS NOT NULL AND task_id NOT IN (SELECT id FROM tasks))))",
            p![day, day],
        )?;
        app.db.x("DELETE FROM attachments WHERE issue_id IS NOT NULL AND issue_id NOT IN (SELECT id FROM issues)", p![])?;
        let gone = app.db.q(
            "SELECT id FROM phone_files f WHERE (taken_at IS NULL AND at < ?) OR (taken_at < ? AND NOT EXISTS
               (SELECT 1 FROM attachments a WHERE a.url = f.path AND (a.removed_at IS NULL OR a.removed_at > ?)))",
            p![iso(now - WAITS), day, day],
        )?;
        for f in &gone {
            app.db.x("DELETE FROM phone_files WHERE id = ?", p![f.id()])?;
        }
        Ok(gone)
    })?;
    for f in gone {
        let _ = std::fs::remove_dir_all(dir.join(f.id().to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_stays_in_its_folder() {
        for (sent, kept) in [
            ("Receipt.pdf", "Receipt.pdf"),
            ("../../etc/passwd", "passwd"),
            ("C:\\a\\b.txt", "b.txt"),
            (".zshrc", "zshrc"),
            ("..", "file"),
            ("  ", "file"),
            ("a\nb:c.png", "a-b-c.png"),
            ("Foto åäö.jpg", "Foto åäö.jpg"),
        ] {
            assert_eq!(clean_name(sent), kept, "{sent}");
        }
        let long = clean_name(&format!("{}.jpeg", "å".repeat(300)));
        assert!(long.len() <= NAME && long.ends_with("å.jpeg"), "{long}");
    }

    #[test]
    fn files_are_counted_by_kind() {
        let of = |names: &[&str]| counted(&names.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(of(&["/a.jpg"]), "1 picture");
        assert_eq!(of(&["/a.jpg", "/b.PNG", "/c.pdf"]), "2 pictures and 1 file");
        assert_eq!(of(&["/a.csv", "/c.pdf"]), "2 files");
    }
}
