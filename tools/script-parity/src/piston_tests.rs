//! Compiler and interpreter smoke checks; native ordered plans are compared
//! separately by the generated-JVM runner.

use yog_script_analyze::{check, system};
use yog_script_run::{Interp, Program, Value};

const SCRIPT: &str = concat!(
    include_str!("../../../src/Simulation/Models/BoardGeometry.ys"),
    "\n",
    include_str!("../../../src/Simulation/BlockCode.ys"),
    "\n",
    include_str!("../../../src/Simulation/FaceDirection.ys"),
    "\n",
    include_str!("../fixtures/Pistons/PushReaction.ys"),
    "\n",
    include_str!("../fixtures/Pistons/PistonMovementPlanner.ys"),
    r#"
bool Smoke() {
    let mut board = new BoardGeometry();
    let mut planner = new PistonMovementPlanner();
    let mut cells = new i32[4];
    for (let mut i = 0; i < 4; i += 1) { cells[i] = i; }
    if (!board.Replace(4, in cells)) { return false; }
    let mut codes = new i32[4];
    codes[0] = 18; codes[1] = 1; codes[2] = 1; codes[3] = 3;
    if (!planner.Plan(in board, in codes, 1, FaceDirection.East, 0)) { return false; }
    if (planner.MoveCount() != 2 || planner.BreakCount() != 1
        || planner.Source(0) != 1 || planner.Destination(1) != 3 || planner.Broken(0) != 3) { return false; }
    if (planner.Plan(in board, in codes, 1, FaceDirection.West, 0)) { return false; }
    return planner.MoveCount() == 0 && planner.BreakCount() == 0 && planner.Source(0) == -1;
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
fn piston_candidate_generates_no_native_services() {
    let checked = check("PistonMovement.ys", SCRIPT);
    assert!(checked.problems.is_empty(), "{:#?}", checked.problems);
    let generated = yog_script_java::compile("PistonMovement.ys", SCRIPT, &checked, "vlsi.parity")
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert!(generated.source.contains("PistonMovementPlanner"));
    assert!(!generated.source.contains("YogServices"));
    assert!(!generated.source.contains("dev.yog.script.Ref<"));
}
