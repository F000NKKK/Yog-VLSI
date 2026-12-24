use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use yog_api::{Message, Schema};

#[derive(Schema)]
pub(super) struct OpenRequest {
    pub owner: String,
    pub token: String,
    pub size: i32,
    pub indices: Vec<i32>,
    pub state: Vec<i32>,
    pub has_ticked: bool,
}

#[derive(Schema)]
pub(super) struct MotionOpenRequest {
    pub owner: String,
    pub token: String,
    pub size: i32,
    pub indices: Vec<i32>,
    pub state: Vec<i32>,
    pub has_ticked: bool,
    pub quiet: bool,
}

#[derive(Schema)]
pub(super) struct InventoryOpenRequest {
    pub owner: String,
    pub token: String,
    pub frame: Vec<i32>,
}

#[derive(Schema)]
pub(super) struct AdvanceRequest {
    owner: String,
    token: String,
    epoch: String,
    pub updates: Vec<i32>,
    pub budget: i32,
}

#[derive(Schema)]
pub(super) struct Request {
    owner: String,
    token: String,
    epoch: String,
}

#[derive(Schema)]
pub(super) struct CloseRequest {
    owner: String,
    token: String,
}

#[derive(Clone)]
pub(super) struct Session {
    pub owner: String,
    pub token: String,
    pub epoch: String,
}

impl Session {
    pub(super) fn advance(&self, updates: Vec<i32>, budget: i32) -> AdvanceRequest {
        AdvanceRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
            epoch: self.epoch.clone(),
            updates,
            budget,
        }
    }

    pub(super) fn request(&self) -> Request {
        Request {
            owner: self.owner.clone(),
            token: self.token.clone(),
            epoch: self.epoch.clone(),
        }
    }

    pub(super) fn close(&self) -> CloseRequest {
        CloseRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
        }
    }
}

pub(super) trait Transport {
    fn open(&mut self, request: &OpenRequest) -> Option<String>;
    fn advance(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn close(&mut self, request: &CloseRequest) -> Option<bool>;
    fn open_motion(&mut self, request: &MotionOpenRequest) -> Option<String>;
    fn advance_motion(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot_motion(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String>;
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>>;
}

/// Production-shaped adapter, not connected to a board in this release.
pub(super) struct GameBus;

impl Transport for GameBus {
    fn open(&mut self, request: &OpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_open", request)
    }
    fn advance(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_advance", request)
    }
    fn snapshot(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_snapshot", request)
    }
    fn close(&mut self, request: &CloseRequest) -> Option<bool> {
        yog_api::call_export("yog-vlsi", "resident_close", request)
    }
    fn open_motion(&mut self, request: &MotionOpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_motion_open", request)
    }
    fn advance_motion(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_motion_advance", request)
    }
    fn snapshot_motion(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_motion_snapshot", request)
    }
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_inventory_open", request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_advance", request)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_snapshot", request)
    }
}

/// Actual Rust Message bytes over a local process pipe, decoded and encoded
/// using the generated Java provider records and YogBus. No JNI emulation.
pub(super) struct Process {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    pub discard_next: bool,
    pub corrupt_next_motion_snapshot: bool,
    pub corrupt_next_inventory_snapshot: bool,
}

impl Process {
    pub(super) fn start() -> Self {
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
        }
    }

    fn call<A: Schema, R: Schema>(&mut self, method: u8, request: &A) -> Option<R> {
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

    pub(super) fn reload(&mut self) {
        let _: bool = self.call(5, &false).unwrap();
    }

    pub(super) fn finish(mut self) {
        self.input.write_all(&[0]).unwrap();
        self.input.flush().unwrap();
        assert!(self.child.wait().unwrap().success());
    }
}

impl Transport for Process {
    fn open(&mut self, request: &OpenRequest) -> Option<String> {
        self.call(1, request)
    }
    fn advance(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        self.call(2, request)
    }
    fn snapshot(&mut self, request: &Request) -> Option<Vec<i32>> {
        self.call(3, request)
    }
    fn close(&mut self, request: &CloseRequest) -> Option<bool> {
        self.call(4, request)
    }
    fn open_motion(&mut self, request: &MotionOpenRequest) -> Option<String> {
        self.call(6, request)
    }
    fn advance_motion(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        self.call(7, request)
    }
    fn snapshot_motion(&mut self, request: &Request) -> Option<Vec<i32>> {
        let mut reply: Vec<i32> = self.call(8, request)?;
        if std::mem::take(&mut self.corrupt_next_motion_snapshot) {
            // A well-encoded but inconsistent geometry frame: the native
            // owner must reject it without importing or retrying remote state.
            let count = reply.get_mut(3)?;
            *count += 1;
        }
        Some(reply)
    }
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String> {
        self.call(9, request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        self.call(10, request)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        let mut reply: Vec<i32> = self.call(11, request)?;
        if std::mem::take(&mut self.corrupt_next_inventory_snapshot) {
            // A well-encoded but inconsistent RNG bit pattern.
            *reply.get_mut(7)? ^= 1;
        }
        Some(reply)
    }
}
