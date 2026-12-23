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

pub struct Session {
    owner: String,
    token: String,
    epoch: String,
}

impl Session {
    pub fn fresh() -> Option<Self> {
        Self::open(
            uuid::Uuid::new_v4().to_string(),
            uuid::Uuid::new_v4().to_string(),
        )
    }

    pub fn reopen(&self) -> Option<Self> {
        Self::open(self.owner.clone(), uuid::Uuid::new_v4().to_string())
    }

    fn open(owner: String, token: String) -> Option<Self> {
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
        match yog_api::call_export::<_, String>("yog-vlsi", "resident_open", &request) {
            Some(epoch) if !epoch.is_empty() => Some(Self {
                owner,
                token,
                epoch,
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
            "resident_advance",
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
            "resident_snapshot",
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
