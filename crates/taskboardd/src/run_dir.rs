//! A throwaway board that may run work (`scripts/dev-app.sh --name <name> --runner`).
//!
//! `TASKBOARD_RUN_DIR` names the one folder it may use: its own Midna's home and its own project are
//! both in there. Set, the runner stays off unless this process's Midna is that one, and no worktree
//! or terminal opens anywhere else, so such a board never reaches the owner's terminals or repos.

use std::path::{Path, PathBuf};

use crate::config::Config;

/// Where this process's Midna calls go: the CLI reads these two from the environment.
pub struct MidnaEnv {
    pub home: Option<PathBuf>,
    pub socket: Option<PathBuf>,
}

impl MidnaEnv {
    pub fn current() -> MidnaEnv {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        MidnaEnv { home: var("MIDNA_HOME"), socket: var("MIDNA_SOCKET") }
    }
}

/// Whether `path` exists and is `dir` or in it, links followed.
pub fn holds(dir: &Path, path: &Path) -> bool {
    match (dir.canonicalize(), path.canonicalize()) {
        (Ok(d), Ok(p)) => p.starts_with(d),
        _ => false,
    }
}

/// Turns the runner off when the board has a run folder and its Midna isn't in there. Returns why.
pub fn guard(cfg: &mut Config, midna: &MidnaEnv) -> Option<String> {
    let dir = cfg.run_dir.as_deref().filter(|_| cfg.runner)?;
    let inside = |p: Option<&Path>| p.is_some_and(|p| holds(dir, p));
    if inside(midna.home.as_deref()) && inside(midna.socket.as_deref()) && inside(Some(&cfg.midna_socket)) {
        return None;
    }
    let why = format!("the runner stays off: this board's own Midna isn't running in {}", dir.display());
    cfg.runner = false;
    Some(why)
}

/// Why no work may run in `cwd`, if it may not.
pub fn refuses(cfg: &Config, cwd: &str) -> Option<String> {
    let dir = cfg.run_dir.as_deref()?;
    (!holds(dir, Path::new(cwd))).then(|| format!("this throwaway board only works in {}, not in {cwd}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run folder with a Midna home and socket in it, and a board pointed at them with its runner on.
    fn setup() -> (tempfile::TempDir, Config, MidnaEnv) {
        let t = tempfile::tempdir().unwrap();
        let run = t.path().join("run");
        let home = run.join("midna");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(t.path().join("owner")).unwrap();
        for d in [&home, &t.path().join("owner")] {
            std::fs::write(d.join("midnad.sock"), "").unwrap();
        }
        let mut cfg = Config::for_tests(&t.path().join("data"));
        cfg.runner = true;
        cfg.midna_socket = home.join("midnad.sock");
        cfg.run_dir = Some(run);
        let env = MidnaEnv { home: Some(home.clone()), socket: Some(home.join("midnad.sock")) };
        (t, cfg, env)
    }

    #[test]
    fn runs_with_its_own_midna() {
        let (_t, mut cfg, env) = setup();
        assert_eq!(guard(&mut cfg, &env), None);
        assert!(cfg.runner);
    }

    #[test]
    fn stays_off_when_any_of_it_is_the_owners() {
        let (t, cfg, _) = setup();
        let own = cfg.midna_socket.clone();
        let own_home = own.parent().map(Path::to_path_buf);
        let owners = t.path().join("owner/midnad.sock");
        let owners_home = owners.parent().map(Path::to_path_buf);
        for (home, socket, rpc) in [
            (None, None, &own),
            (own_home.clone(), None, &own),
            (None, Some(own.clone()), &own),
            (owners_home, Some(own.clone()), &own),
            (own_home.clone(), Some(owners.clone()), &own),
            (own_home.clone(), Some(own.clone()), &owners),
        ] {
            let mut c = cfg.clone();
            c.midna_socket = rpc.clone();
            assert!(guard(&mut c, &MidnaEnv { home, socket }).is_some());
            assert!(!c.runner);
        }
    }

    #[test]
    fn stays_off_once_the_folder_is_gone() {
        let (_t, mut cfg, env) = setup();
        std::fs::remove_dir_all(cfg.run_dir.as_ref().unwrap()).unwrap();
        assert!(guard(&mut cfg, &env).is_some());
        assert!(!cfg.runner);
    }

    #[test]
    fn a_board_without_a_run_folder_is_left_alone() {
        let (_t, mut cfg, _) = setup();
        cfg.run_dir = None;
        assert_eq!(guard(&mut cfg, &MidnaEnv { home: None, socket: None }), None);
        assert!(cfg.runner);
        assert_eq!(refuses(&cfg, "/anywhere"), None);
    }

    #[test]
    fn terminals_open_only_in_the_run_folder() {
        let (t, cfg, _) = setup();
        let run = cfg.run_dir.clone().unwrap();
        let slot = run.join("project/.claude/worktrees/slot-1");
        std::fs::create_dir_all(&slot).unwrap();
        assert_eq!(refuses(&cfg, slot.to_str().unwrap()), None);
        let owner = t.path().join("owner");
        assert!(refuses(&cfg, owner.to_str().unwrap()).is_some());
        assert!(refuses(&cfg, run.join("../owner").to_str().unwrap()).is_some());
        // Making a link takes administrator rights on Windows.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&owner, run.join("link")).unwrap();
            assert!(refuses(&cfg, run.join("link").to_str().unwrap()).is_some());
        }
    }
}
