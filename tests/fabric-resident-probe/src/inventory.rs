//! Exact native checkpoint oracle across the actual JNI bus.
use super::{inventory_fixture::*, Session};

fn step(session: &Session, changes: &[i32], reply: &[i32], frame: &[i32]) -> bool {
    session.advance(changes.to_vec(), 8).as_deref() == Some(reply)
        && session.snapshot().as_deref() == Some(frame)
}

pub fn startup() -> Option<Session> {
    let session = Session::fresh_inventory(INITIAL)?;
    if session.snapshot().as_deref() != Some(INITIAL)
        || !step(&session, &[0, 15, 12, 15], EXTEND_REPLY, EXTEND_FRAME)
        || !step(&session, &[0, 0, 12, 0], RETRACT_REPLY, RETRACT_FRAME)
        || !step(
            &session,
            &[0, 15, 12, 15],
            EXTEND_AGAIN_REPLY,
            EXTEND_AGAIN_FRAME,
        )
        || session.advance(vec![0, 7, 38, 1], 32) != Some(vec![])
        || session.snapshot().as_deref() != Some(EXTEND_AGAIN_FRAME)
    {
        return None;
    }
    yog_api::info!(
        "VLSI-INVENTORY START PASS: actual JNI native checkpoint, items, geometry and RNG"
    );
    Some(session)
}

pub fn after_reload(stale: &Session) -> Option<bool> {
    if !stale.snapshot()?.is_empty() {
        return None;
    }
    let fresh = stale.reopen_inventory(EXTEND_FRAME)?;
    let ok = !fresh.same_epoch(stale)
        && stale.advance(vec![0, 0, 12, 0], 8) == Some(vec![])
        && stale.close() == Some(false)
        && fresh.snapshot().as_deref() == Some(EXTEND_FRAME)
        && step(&fresh, &[0, 0, 12, 0], RETRACT_REPLY, RETRACT_FRAME)
        && step(
            &fresh,
            &[0, 15, 12, 15],
            EXTEND_AGAIN_REPLY,
            EXTEND_AGAIN_FRAME,
        )
        && fresh.close() == Some(true);
    if ok {
        yog_api::info!(
            "VLSI-INVENTORY RELOAD PASS: old lease rejected, authoritative inventory restored"
        );
    }
    Some(ok)
}
