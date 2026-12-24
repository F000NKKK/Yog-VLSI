//! Typed inventory lease transport shared by the real adapter and tests.
use yog_api::Schema;

#[derive(Schema)]
pub(crate) struct InventoryOpenRequest {
    pub owner: String,
    pub token: String,
    pub frame: Vec<i32>,
}

#[derive(Schema)]
pub(crate) struct AdvanceRequest {
    owner: String,
    token: String,
    epoch: String,
    pub updates: Vec<i32>,
    pub budget: i32,
}

#[derive(Schema)]
pub(crate) struct Request {
    owner: String,
    token: String,
    epoch: String,
}

#[derive(Schema)]
pub(crate) struct CloseRequest {
    owner: String,
    token: String,
}

#[derive(Clone)]
pub(crate) struct Session {
    pub owner: String,
    pub token: String,
    pub epoch: String,
}

impl Session {
    pub(crate) fn advance(&self, updates: Vec<i32>, budget: i32) -> AdvanceRequest {
        AdvanceRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
            epoch: self.epoch.clone(),
            updates,
            budget,
        }
    }

    pub(crate) fn request(&self) -> Request {
        Request {
            owner: self.owner.clone(),
            token: self.token.clone(),
            epoch: self.epoch.clone(),
        }
    }

    pub(crate) fn close(&self) -> CloseRequest {
        CloseRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
        }
    }
}

pub(crate) trait InventoryTransport {
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String>;
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn close(&mut self, request: &CloseRequest) -> Option<bool>;
}

pub(crate) struct GameBus;

impl InventoryTransport for GameBus {
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_inventory_open", request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_advance", request)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_snapshot", request)
    }
    fn close(&mut self, request: &CloseRequest) -> Option<bool> {
        yog_api::call_export("yog-vlsi", "resident_close", request)
    }
}
