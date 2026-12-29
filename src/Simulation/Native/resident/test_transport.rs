//! Actual local generated JVM process for typed transport tests.
use super::transport::{
    AdvanceRequest, CloseRequest, InventoryOpenRequest, NestedAdvanceRequest, NestedOpenRequest,
    Request, ResidentTransport,
};
use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use yog_api::{Message, Schema};

/// Actual Rust Message bytes over a local process pipe, decoded and encoded
/// using the generated Java provider records and YogBus. No JNI emulation.
pub(crate) struct Process {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    pub discard_next: bool,
    pub corrupt_next_motion_snapshot: bool,
    pub corrupt_next_inventory_snapshot: bool,
    pub corrupt_next_inventory_reply: bool,
    pub corrupt_next_nested_inspect: bool,
    pub calls: [usize; 16],
}

impl Process {
    pub(crate) fn start() -> Self {
        let mut child = Command::new(std::env::var_os("VLSI_RESIDENT_JAVA").unwrap())
            .arg("-cp")
            .arg(std::env::var_os("VLSI_RESIDENT_CLASSPATH").unwrap())
            .arg("vlsi.parity.ResidentServiceProcess")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("generated JVM service process");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        Self {
            child,
            input,
            output,
            discard_next: false,
            corrupt_next_motion_snapshot: false,
            corrupt_next_inventory_snapshot: false,
            corrupt_next_inventory_reply: false,
            corrupt_next_nested_inspect: false,
            calls: [0; 16],
        }
    }

    pub(crate) fn call<A: Schema, R: Schema>(&mut self, method: u8, request: &A) -> Option<R> {
        self.calls[method as usize] += 1;
        let bytes = request.to_bytes();
        self.input.write_all(&[method]).unwrap();
        self.input
            .write_all(&(bytes.len() as u32).to_le_bytes())
            .unwrap();
        self.input.write_all(&bytes).unwrap();
        self.input.flush().unwrap();
        let mut size = [0; 4];
        self.output.read_exact(&mut size).unwrap();
        let mut bytes = vec![0; u32::from_le_bytes(size) as usize];
        self.output.read_exact(&mut bytes).unwrap();
        if std::mem::take(&mut self.discard_next) {
            return None;
        }
        R::from_bytes(&bytes)
    }

    pub(crate) fn reload(&mut self) {
        let _: bool = self.call(5, &false).unwrap();
    }

    pub(crate) fn finish(mut self) {
        self.input.write_all(&[0]).unwrap();
        self.input.flush().unwrap();
        assert!(self.child.wait().unwrap().success());
    }
}

impl ResidentTransport for Process {
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String> {
        self.call(9, request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        let mut reply: Vec<i32> = self.call(10, request)?;
        if std::mem::take(&mut self.corrupt_next_inventory_reply) {
            // Real remote call executed; corrupt the final level on the
            // transport boundary, not the native authority.
            *reply.last_mut()? = 16;
        }
        Some(reply)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        let mut reply: Vec<i32> = self.call(11, request)?;
        if std::mem::take(&mut self.corrupt_next_inventory_snapshot) {
            *reply.get_mut(7)? ^= 1;
        }
        Some(reply)
    }
    fn open_nested(&mut self, request: &NestedOpenRequest) -> Option<String> {
        self.call(12, request)
    }
    fn advance_nested(&mut self, request: &NestedAdvanceRequest) -> Option<Vec<i32>> {
        self.call(13, request)
    }
    fn inspect_nested(&mut self, request: &Request) -> Option<Vec<i32>> {
        let mut reply: Vec<i32> = self.call(15, request)?;
        if std::mem::take(&mut self.corrupt_next_nested_inspect) {
            *reply.last_mut()? ^= 1;
        }
        Some(reply)
    }
    fn close(&mut self, request: &CloseRequest) -> Option<bool> {
        self.call(4, request)
    }
}
