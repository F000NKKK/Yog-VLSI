//! Requests on the real Yog native-to-script bus.
use yog_api::Schema;

const INPUT_PORT: i32 = 23;
const OUTPUT_PORT: i32 = 23 | (1 << 8);
const REDSTONE_WIRE: i32 = 3;

#[derive(Schema)]
struct Open {
    owner: String,
    token: String,
    size: i32,
    indices: Vec<i32>,
    state: Vec<i32>,
    has_ticked: bool,
}

#[derive(Schema)]
struct MotionOpen {
    owner: String,
    token: String,
    size: i32,
    indices: Vec<i32>,
    state: Vec<i32>,
    has_ticked: bool,
    quiet: bool,
}

#[derive(Schema)]
struct InventoryOpen {
    owner: String,
    token: String,
    frame: Vec<i32>,
}

#[derive(Schema)]
struct Advance {
    owner: String,
    token: String,
    epoch: String,
    updates: Vec<i32>,
    budget: i32,
}

#[derive(Schema)]
struct Snapshot {
    owner: String,
    token: String,
    epoch: String,
}

#[derive(Schema)]
struct Close {
    owner: String,
    token: String,
}

#[derive(Clone, Copy)]
enum Mode {
    Static,
    Motion,
    Inventory,
}

pub struct Session {
    owner: String,
    token: String,
    epoch: String,
    mode: Mode,
}

impl Session {
    pub fn fresh() -> Option<Self> {
        Self::open(
            uuid::Uuid::new_v4().to_string(),
            uuid::Uuid::new_v4().to_string(),
            Mode::Static,
        )
    }

    pub fn fresh_motion() -> Option<Self> {
        Self::open(
            uuid::Uuid::new_v4().to_string(),
            uuid::Uuid::new_v4().to_string(),
            Mode::Motion,
        )
    }

    pub fn fresh_inventory(frame: &[i32]) -> Option<Self> {
        Self::open_inventory(uuid::Uuid::new_v4().to_string(), frame)
    }

    pub fn reopen_inventory(&self, frame: &[i32]) -> Option<Self> {
        Self::open_inventory(self.owner.clone(), frame)
    }

    fn open_inventory(owner: String, frame: &[i32]) -> Option<Self> {
        let token = uuid::Uuid::new_v4().to_string();
        let reply = yog_api::call_export::<_, String>(
            "yog-vlsi",
            "resident_inventory_open",
            &InventoryOpen {
                owner: owner.clone(),
                token: token.clone(),
                frame: frame.to_vec(),
            },
        );
        Self::from_reply(owner, token, Mode::Inventory, reply)
    }

    pub fn reopen(&self) -> Option<Self> {
        Self::open(
            self.owner.clone(),
            uuid::Uuid::new_v4().to_string(),
            self.mode,
        )
    }

    fn open(owner: String, token: String, mode: Mode) -> Option<Self> {
        let reply = match mode {
            Mode::Static => {
                let request = Open {
                    owner: owner.clone(),
                    token: token.clone(),
                    size: 4,
                    indices: vec![0, 1, 2],
                    state: vec![
                        INPUT_PORT,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        REDSTONE_WIRE,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        OUTPUT_PORT,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                    ],
                    has_ticked: false,
                };
                yog_api::call_export::<_, String>("yog-vlsi", "resident_open", &request)
            }
            Mode::Motion => {
                let indices = vec![0, 1, 2, 11, 19];
                let mut state = vec![0; indices.len() * 8];
                state[0] = INPUT_PORT;
                state[8] = 18 + 2 * 256 + 4096; // east sticky piston
                state[16] = 8; // redstone block
                state[17] = 15;
                state[24] = REDSTONE_WIRE;
                state[32] = OUTPUT_PORT;
                let request = MotionOpen {
                    owner: owner.clone(),
                    token: token.clone(),
                    size: 8,
                    indices,
                    state,
                    has_ticked: false,
                    quiet: false,
                };
                yog_api::call_export::<_, String>("yog-vlsi", "resident_motion_open", &request)
            }
            Mode::Inventory => return None,
        };
        Self::from_reply(owner, token, mode, reply)
    }

    fn from_reply(owner: String, token: String, mode: Mode, reply: Option<String>) -> Option<Self> {
        match reply {
            Some(epoch) if !epoch.is_empty() => Some(Self {
                owner,
                token,
                epoch,
                mode,
            }),
            _ => {
                // A failed acknowledgement does not prove that the open failed.
                let _ = yog_api::call_export::<_, bool>(
                    "yog-vlsi",
                    "resident_close",
                    &Close { owner, token },
                );
                None
            }
        }
    }

    pub fn advance(&self, updates: Vec<i32>, budget: i32) -> Option<Vec<i32>> {
        yog_api::call_export(
            "yog-vlsi",
            match self.mode {
                Mode::Static => "resident_advance",
                Mode::Motion => "resident_motion_advance",
                Mode::Inventory => "resident_inventory_advance",
            },
            &Advance {
                owner: self.owner.clone(),
                token: self.token.clone(),
                epoch: self.epoch.clone(),
                updates,
                budget,
            },
        )
    }

    pub fn snapshot(&self) -> Option<Vec<i32>> {
        yog_api::call_export(
            "yog-vlsi",
            match self.mode {
                Mode::Static => "resident_snapshot",
                Mode::Motion => "resident_motion_snapshot",
                Mode::Inventory => "resident_inventory_snapshot",
            },
            &Snapshot {
                owner: self.owner.clone(),
                token: self.token.clone(),
                epoch: self.epoch.clone(),
            },
        )
    }

    pub fn close(&self) -> Option<bool> {
        yog_api::call_export(
            "yog-vlsi",
            "resident_close",
            &Close {
                owner: self.owner.clone(),
                token: self.token.clone(),
            },
        )
    }

    pub fn same_epoch(&self, other: &Self) -> bool {
        self.epoch == other.epoch
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
