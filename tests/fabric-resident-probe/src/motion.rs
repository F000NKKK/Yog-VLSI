//! Actual JNI geometry-aware lease smoke in an isolated test server.
use super::Session;

fn check(session: &Session, input: i32) -> bool {
    let Some(reply) = session.advance(vec![0, input], 32) else {
        return false;
    };
    let Some(snapshot) = session.snapshot() else {
        return false;
    };
    let Some(rows) = snapshot.get(4..) else {
        return false;
    };
    let (cells, rest) = rows.as_chunks::<9>();
    let extended = input > 0;
    let expected_indices: &[i32] = if extended {
        &[0, 1, 2, 3, 11, 19]
    } else {
        &[0, 1, 2, 11, 19]
    };
    let piston_code = 18 + 2 * 256 + 4096 + if extended { 8192 } else { 0 };
    if reply.len() != 4
        || reply[1] != 1
        || reply[2] != 19
        || snapshot[0] != 1
        || snapshot[1] != 1
        || snapshot[2] != 1
        || usize::try_from(snapshot[3]).ok() != Some(expected_indices.len())
        || !rest.is_empty()
        || !cells
            .iter()
            .map(|row| row[0])
            .eq(expected_indices.iter().copied())
    {
        return false;
    }
    cells[0][6] == input
        && cells[1][1] == piston_code
        && if extended {
            cells[2][1] % 256 == 19 && cells[3][1] == 8
        } else {
            cells[2][1] == 8
        }
        && cells.last().is_some_and(|row| row[2] == reply[3])
}

pub fn startup() -> Option<Session> {
    let session = Session::fresh_motion()?;
    if !check(&session, 15) || !check(&session, 0) || !check(&session, 15) {
        return None;
    }
    let before = session.snapshot()?;
    if session.advance(vec![0, 7, 19, 1], 32) != Some(vec![]) || session.snapshot() != Some(before)
    {
        return None;
    }
    yog_api::info!("VLSI-MOTION START PASS: actual JNI dynamic geometry and rejected frame");
    Some(session)
}

pub fn after_reload(stale: &Session) -> Option<bool> {
    if !stale.snapshot()?.is_empty() {
        return None;
    }
    let fresh = stale.reopen()?;
    let ok = !fresh.same_epoch(stale)
        && stale.advance(vec![0, 0], 32) == Some(vec![])
        && stale.close() == Some(false)
        && check(&fresh, 15)
        && check(&fresh, 0)
        && fresh.close() == Some(true);
    if ok {
        yog_api::info!("VLSI-MOTION RELOAD PASS: old epoch rejected and fresh geometry restored");
    }
    Some(ok)
}
