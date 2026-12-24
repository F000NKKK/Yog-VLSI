use yog_api::Schema;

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

pub(super) use crate::vm::resident::transport::{
    AdvanceRequest, CloseRequest, InventoryOpenRequest, Request, Session,
};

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
        crate::vm::resident::transport::InventoryTransport::open_inventory(
            &mut crate::vm::resident::transport::GameBus,
            request,
        )
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        crate::vm::resident::transport::InventoryTransport::advance_inventory(
            &mut crate::vm::resident::transport::GameBus,
            request,
        )
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        crate::vm::resident::transport::InventoryTransport::snapshot_inventory(
            &mut crate::vm::resident::transport::GameBus,
            request,
        )
    }
}

pub(super) use crate::vm::resident::test_transport::Process;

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
        crate::vm::resident::transport::InventoryTransport::open_inventory(self, request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        crate::vm::resident::transport::InventoryTransport::advance_inventory(self, request)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        crate::vm::resident::transport::InventoryTransport::snapshot_inventory(self, request)
    }
}
