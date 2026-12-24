//! Dedicated-server-only smoke probe. Never install in a production world.
mod display;
mod inventory;
mod inventory_fixture;
mod motion;
mod port;
mod service;
mod workbench;

use service::Session;
use std::sync::{Arc, Mutex};
use yog_api::{Mod, Registry};

struct Probe;

struct ProbeLeases {
    electrical: Session,
    motion: Session,
    inventory: Session,
}

fn check(session: &Session, input: i32) -> bool {
    let Some(reply) = session.advance(vec![0, input], 32) else {
        return false;
    };
    let Some(snapshot) = session.snapshot() else {
        return false;
    };
    // Two header words, three eight-word cells; first input value retained.
    reply.len() == 4
        && reply[2] == 2
        && snapshot.len() == 26
        && snapshot[7] == input
        && snapshot[19] == reply[3]
}

fn startup() -> Option<Session> {
    let a = Session::fresh()?;
    let Some(b) = Session::fresh() else {
        let _ = a.close();
        return None;
    };
    let ok = check(&a, 15)
        && check(&b, 0)
        && a.same_epoch(&b)
        && a.snapshot()?.get(7) == Some(&15)
        && b.snapshot()?.get(7) == Some(&0);
    let before = a.snapshot()?;
    let rejected = a.advance(vec![0, 7, 2, 1], 32) == Some(vec![]) && a.snapshot() == Some(before);
    let closed = b.close() == Some(true) && b.snapshot() == Some(vec![]);
    let replacement = b.reopen()?;
    let isolated =
        b.close() == Some(false) && check(&replacement, 11) && replacement.close() == Some(true);
    if ok && rejected && closed && isolated {
        Some(a)
    } else {
        let _ = a.close();
        None
    }
}

fn after_reload(stale: &Session) -> Option<bool> {
    // When the provider is temporarily absent, retry after the next tick.
    if !stale.snapshot()?.is_empty() {
        return None;
    }
    let fresh = stale.reopen()?;
    let ok = !fresh.same_epoch(stale)
        && stale.snapshot() == Some(vec![])
        && stale.advance(vec![0, 11], 32) == Some(vec![])
        && stale.close() == Some(false)
        && check(&fresh, 7)
        && fresh.close() == Some(true);
    Some(ok)
}

impl Mod for Probe {
    fn register(registry: &mut Registry) {
        let lease = Arc::new(Mutex::new(None));
        let started = lease.clone();
        registry.on::<yog_api::event::server::life::Started, _>(move |_, _| {
            let session = if port::verify("START")
                && display::verify("START")
                && workbench::verify("START")
            {
                startup().and_then(|electrical| {
                    let motion = motion::startup()?;
                    let inventory = inventory::startup()?;
                    Some(ProbeLeases {
                        electrical,
                        motion,
                        inventory,
                    })
                })
            } else {
                None
            };
            if session.is_some() {
                yog_api::info!("VLSI-RESIDENT START PASS: actual JNI open/advance/snapshot/close");
            } else {
                yog_api::error!("VLSI-RESIDENT START FAIL");
            }
            if let Ok(mut state) = started.lock() {
                *state = session;
            }
        });
        let ticking = lease.clone();
        let reload_marker =
            std::env::var_os("VLSI_RESIDENT_RELOAD_MARKER").map(std::path::PathBuf::from);
        registry.on::<yog_api::event::server::game::Tick, _>(move |_, _| {
            if !reload_marker
                .as_ref()
                .is_some_and(|marker| marker.is_file())
            {
                return;
            }
            let Ok(mut state) = ticking.lock() else {
                return;
            };
            let Some(stale) = state.as_ref() else {
                return;
            };
            let Some(ok) = after_reload(&stale.electrical) else {
                return;
            };
            let Some(motion_ok) = motion::after_reload(&stale.motion) else {
                return;
            };
            let Some(inventory_ok) = inventory::after_reload(&stale.inventory) else {
                return;
            };
            if ok
                && motion_ok
                && inventory_ok
                && port::verify("RELOAD")
                && display::verify("RELOAD")
                && workbench::verify("RELOAD")
            {
                yog_api::info!("VLSI-RESIDENT RELOAD PASS: old epoch rejected, fresh lease works");
            } else {
                yog_api::error!("VLSI-RESIDENT RELOAD FAIL");
            }
            *state = None;
        });
        registry.on::<yog_api::event::server::life::Stopping, _>(move |_, _| {
            if let Ok(mut state) = lease.lock() {
                drop(state.take());
            }
        });
    }
}
yog_api::export_mod!(Probe);
