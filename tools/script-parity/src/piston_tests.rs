//! Compiler and interpreter smoke checks; native ordered plans are compared
//! separately by the generated-JVM runner.

use yog_script_analyze::{check, system};
use yog_script_run::{Interp, Program, Value};

const SCRIPT: &str = concat!(
    include_str!("../../../src/simulation/cells/models/BoardGeometry.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/BlockCode.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/FaceDirection.ys"),
    "\n",
    include_str!("../../../src/simulation/pistons/models/PushReaction.ys"),
    "\n",
    include_str!("../../../src/simulation/pistons/systems/PistonMovementPlanner.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/CellState.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/CellChange.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/CellChanges.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/CellColumns.ys"),
    "\n",
    include_str!("../../../src/simulation/cells/models/CellBoard.ys"),
    "\n",
    include_str!("../../../src/simulation/pistons/systems/PistonMotionSystem.ys"),
    "\n",
    include_str!("../fixtures/pistons/PistonMotionFixture.ys"),
    r#"
bool Smoke() {
    let mut board = new CellBoard();
    let mut planner = new PistonMovementPlanner();
    let mut cells = new i32[4];
    for (let mut i = 0; i < 4; i += 1) { cells[i] = i; }
    let mut state = new i32[32];
    state[0] = 18; state[8] = 1; state[16] = 1; state[24] = 3;
    if (!board.Initialize(4, in cells, in state)) { return false; }
    if (!planner.Plan(in board, 1, FaceDirection.East, 0)) { return false; }
    if (planner.MoveCount != 2 || planner.BreakCount != 1
        || planner.Source(0) != 1 || planner.Destination(1) != 3 || planner.Broken(0) != 3) { return false; }
    if (planner.Plan(in board, 1, FaceDirection.West, 0)) { return false; }
    return planner.MoveCount == 0 && planner.BreakCount == 0 && planner.Source(0) == -1;
}
bool MotionSmoke() {
    let mut motion = new PistonMotionFixture();
    let mut cells = new i32[2]; cells[1] = 1;
    let mut state = new i32[16]; state[0] = 18 + 2 * 256 + 4096; state[8] = 1;
    state[9] = 7; state[10] = 8; state[11] = 9; state[12] = 11;
    state[13] = 12; state[14] = -1; state[15] = 63;
    if (!motion.Initialize(4, in cells, in state) || !motion.Extend(0)) { return false; }
    let pushed = motion.At(2);
    if (motion.Count != 3 || pushed.Code != 1 || pushed.Power != 7 || pushed.Watched != -1) { return false; }
    if (!motion.Retract(0) || motion.Count != 2) { return false; }
    let pulled = motion.At(1);
    return pulled.Code == 1 && pulled.Power == 7 && pulled.Strong == 8 && pulled.Weak == 9
        && pulled.Timer == 11 && pulled.Port == 12 && pulled.Watched == -1 && pulled.Points == 63
        && motion.At(2).Code == 0;
}
"#
);

#[test]
fn piston_candidate_handles_push_break_and_failed_replan() {
    let checked = check("PistonMovement.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let program = Program::of(&[&system::DECLS, &checked.file.decls]);
    let result = Interp::new(&program)
        .call("Smoke", vec![])
        .expect("piston plan");
    assert!(matches!(result, Value::Bool(true)));
}

#[test]
fn piston_motion_preserves_cell_state_on_push_and_pull() {
    let checked = check("PistonMovement.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let program = Program::of(&[&system::DECLS, &checked.file.decls]);
    let result = Interp::new(&program)
        .call("MotionSmoke", vec![])
        .expect("piston motion");
    assert!(matches!(result, Value::Bool(true)));
}

#[test]
fn piston_candidate_generates_no_native_services() {
    let checked = check("PistonMovement.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let generated = yog_script_java::compile("PistonMovement.ys", SCRIPT, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(generated.source.contains("PistonMovementPlanner"));
    assert!(!generated.source.contains("YogServices"));
    // A single mutable board borrow per piston command is intentional.
    assert!(generated.source.contains("PistonMotionFixture"));
}
