//! `mgv --lock`: the machine's locks (`docs/locks.md`) for a command that
//! opens a graphics card device. Without the flag mgv takes nothing,
//! whatever `MOONGLOW_LOCKS_HELD` says.

use mg_lock::common::{say, wait_limit};
use mg_lock::file::FileLock;
use mg_lock::order::{self, Taking};
use mg_lock::quiet;
use mg_lock::slots::{self, Slot, TakeError};

use super::{Cli, Cmd};

/// The exit status of a refusal or an order error (`EX_TEMPFAIL`).
pub(crate) const REFUSED: u8 = 75;

/// What to take: each lock is taken (true) or left to a holder above.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    pub(crate) quiet: bool,
    pub(crate) gpu: bool,
}

impl Plan {
    const NOTHING: Plan = Plan { quiet: false, gpu: false };
}

/// What `--lock` takes for a command that does (`device`) or does not open
/// a device, under the locks `held` (an ancestor's `MOONGLOW_LOCKS_HELD`).
/// Without the flag, or for a command with no device, nothing, and `held`
/// is not looked at. `Err` is an order error: what the caller holds
/// cannot be taken under.
pub(crate) fn plan(flag: bool, device: bool, held: &[String]) -> Result<Plan, String> {
    if !flag || !device {
        return Ok(Plan::NOTHING);
    }
    let one = |name: &str| -> Result<bool, String> {
        let rank = order::rank(name, None)?;
        Ok(order::check(name, rank, false, held)? == Taking::Take)
    };
    // (`gpu` held: the caller's slot covers the run.)
    Ok(Plan { quiet: one("quiet")?, gpu: one("gpu")? })
}

/// Whether a command opens a graphics card device.
fn opens_device(cmd: &Cmd) -> bool {
    match cmd {
        Cmd::Map { map, .. } => !map.without_device(),
        Cmd::Render { .. }
        | Cmd::Area { .. }
        | Cmd::Turntable { .. }
        | Cmd::Clip { .. }
        | Cmd::Animate { .. }
        | Cmd::Gallery { .. }
        | Cmd::Sheet { .. } => true,
        _ => false,
    }
}

/// The locks taken, given back when dropped (the slot first).
#[derive(Debug)]
pub(crate) struct Held {
    _slot: Option<Slot>,
    _quiet: Option<FileLock>,
}

/// Takes what `--lock` asks for, in the machine's order, waiting up to
/// `common::wait_limit` and saying so on standard error. `Err` is the
/// message of a refusal or an order error.
pub(crate) fn take(cli: &Cli) -> Result<Held, String> {
    let wanted = plan(cli.lock, opens_device(&cli.cmd), &order::held_by_ancestors())?;
    let wait = wait_limit();
    let mut quiet_lock = None;
    if wanted.quiet {
        let dir =
            quiet::folder().ok_or("no folder for the machine's locks (set XDG_STATE_HOME)")?;
        quiet_lock = Some(quiet::share_in(&dir, wait, quiet::SAY_EVERY, &mut |l| say(l))?);
    }
    let mut slot = None;
    if wanted.gpu {
        let dir =
            slots::folder().ok_or("no folder for the machine's locks (set XDG_STATE_HOME)")?;
        let n = slots::count();
        slot = Some(
            slots::take_in(&dir, n, wait, slots::SAY_AFTER, slots::SAY_EVERY, &mut |l| say(l))
                .map_err(|e| match e {
                    TakeError::Refused(said) => said,
                    TakeError::Io(e) => format!("cannot lock {}: {e}", dir.display()),
                })?,
        );
    }
    Ok(Held { _slot: slot, _quiet: quiet_lock })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(list: &str) -> Vec<String> {
        order::parse_held(list)
    }

    #[test]
    fn without_the_flag_nothing_is_taken_whatever_is_held() {
        for list in ["", "quiet", "quiet,gpu", "gpu", "display"] {
            assert_eq!(plan(false, true, &held(list)), Ok(Plan::NOTHING), "{list}");
        }
    }

    #[test]
    fn the_flag_alone_takes_the_quiet_lock_and_a_slot() {
        assert_eq!(plan(true, true, &held("")), Ok(Plan { quiet: true, gpu: true }));
    }

    #[test]
    fn a_command_without_a_device_takes_nothing() {
        assert_eq!(plan(true, false, &held("")), Ok(Plan::NOTHING));
    }

    #[test]
    fn under_a_caller_s_quiet_lock_only_the_slot_is_taken() {
        assert_eq!(plan(true, true, &held("quiet")), Ok(Plan { quiet: false, gpu: true }));
        assert_eq!(
            plan(true, true, &held("quiet-alone,quiet")),
            Ok(Plan { quiet: false, gpu: true })
        );
    }

    #[test]
    fn under_a_caller_s_slot_no_slot_is_taken() {
        assert_eq!(plan(true, true, &held("quiet,gpu")), Ok(Plan { quiet: false, gpu: false }));
        // (A slot without the quiet lock above it is an order error.)
        assert!(plan(true, true, &held("gpu")).is_err());
    }

    #[test]
    fn a_later_lock_held_above_the_quiet_lock_is_an_order_error() {
        assert!(plan(true, true, &held("display")).is_err());
    }

    #[test]
    fn the_devices_commands_are_the_ones_that_take() {
        use clap::Parser;
        let opens = |args: &[&str]| {
            let mut all = vec!["mgv"];
            all.extend_from_slice(args);
            opens_device(&Cli::try_parse_from(all).unwrap().cmd)
        };
        assert!(opens(&["render", "plc_a01"]));
        assert!(opens(&["area", "m.mod", "a"]));
        assert!(opens(&["map", "m.mod", "-o", "out"]));
        assert!(!opens(&["map", "m.mod", "-o", "out", "--graph-only"]));
        assert!(!opens(&["info", "plc_a01"]));
    }
}
