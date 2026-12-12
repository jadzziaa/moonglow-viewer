//! `mgv --lock` from the command line, against a scratch lock folder
//! (`XDG_STATE_HOME`, given to the child only: the machine's real locks are
//! never taken, waited on or deleted). No test opens a graphics card
//! device: the input is one that is not found, which `render` reports after
//! the locks.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use mg_lock::{quiet, slots};

/// A scratch state folder under `target/`, emptied first.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lock").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The lock folders `XDG_STATE_HOME=state` makes (the toolset's).
fn folders(state: &Path) -> (PathBuf, PathBuf) {
    (state.join("moonglow/locks"), state.join("moonglow/locks/gpu"))
}

fn mgv(state: &Path, held: Option<&str>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mgv"));
    cmd.args(["--no-game", "--no-user-dir"]).args(args);
    cmd.env("XDG_STATE_HOME", state).env("MOONGLOW_LOCK_WAIT", "0").env("MG_TEST_GPUS", "1");
    cmd.env_remove("MOONGLOW_LOCKS_HELD");
    if let Some(held) = held {
        cmd.env("MOONGLOW_LOCKS_HELD", held);
    }
    cmd.output().unwrap()
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const NOWHERE: &str = "nowhere_at_all";

#[test]
fn a_quiet_run_refuses_a_locked_command_and_not_an_unlocked_one() {
    let state = scratch("quiet");
    let (quiet_dir, _) = folders(&state);
    let _alone = quiet::hold_in(&quiet_dir, Duration::ZERO, Duration::MAX, &mut |_| {}).unwrap();
    let locked = mgv(&state, None, &["--lock", "render", NOWHERE]);
    assert_eq!(locked.status.code(), Some(75), "{}", said(&locked));
    assert!(said(&locked).contains("kept quiet"), "{}", said(&locked));
    // Without the flag nothing is taken, held or not.
    let free = mgv(&state, None, &["render", NOWHERE]);
    assert_eq!(free.status.code(), Some(1), "{}", said(&free));
    let under = mgv(&state, Some("quiet,gpu"), &["render", NOWHERE]);
    assert_eq!(under.status.code(), Some(1), "{}", said(&under));
    // A command with no device takes nothing, flag or not.
    let info = mgv(&state, None, &["--lock", "info", NOWHERE]);
    assert_eq!(info.status.code(), Some(1), "{}", said(&info));
}

#[test]
fn held_slots_refuse_unless_a_caller_holds_one() {
    let state = scratch("slots");
    let (_, gpu_dir) = folders(&state);
    std::fs::create_dir_all(&gpu_dir).unwrap();
    let _slot = slots::try_take_in(&gpu_dir, 1).unwrap().expect("a free slot");
    let locked = mgv(&state, None, &["--lock", "render", NOWHERE]);
    assert_eq!(locked.status.code(), Some(75), "{}", said(&locked));
    assert!(said(&locked).contains("GPU slots"), "{}", said(&locked));
    // The caller's slot covers the run: no second one is taken.
    let under = mgv(&state, Some("quiet,gpu"), &["--lock", "render", NOWHERE]);
    assert_eq!(under.status.code(), Some(1), "{}", said(&under));
}

#[test]
fn a_free_machine_lets_the_locked_command_run_and_gives_the_locks_back() {
    let state = scratch("free");
    let (_, gpu_dir) = folders(&state);
    let out = mgv(&state, None, &["--lock", "render", NOWHERE]);
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    let slot = slots::try_take_in(&gpu_dir, 1).unwrap();
    assert!(slot.is_some(), "the slot was not given back");
}

#[test]
fn an_order_error_is_refused_too() {
    let state = scratch("order");
    let out = mgv(&state, Some("display"), &["--lock", "render", NOWHERE]);
    assert_eq!(out.status.code(), Some(75), "{}", said(&out));
}
