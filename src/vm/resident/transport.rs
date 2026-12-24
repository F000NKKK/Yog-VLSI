//! Typed resident lease transport shared by the real adapter and tests.
use super::nested_definition::NestedDefinition;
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
pub(crate) struct NestedOpenRequest {
    pub owner: String,
    pub token: String,
    pub size: i32,
    pub indices: Vec<i32>,
    pub state: Vec<i32>,
    pub alus: Vec<i32>,
    pub routes: Vec<i32>,
    pub children: Vec<i32>,
    pub checkpoint: Vec<i32>,
}

#[derive(Schema)]
pub(crate) struct NestedAdvanceRequest {
    pub owner: String,
    pub token: String,
    pub epoch: String,
    pub updates: Vec<i32>,
    pub budget: i32,
    pub new_tick: bool,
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

    pub(crate) fn open_nested(&self, definition: NestedDefinition) -> NestedOpenRequest {
        NestedOpenRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
            size: definition.size,
            indices: definition.indices,
            state: definition.state,
            alus: definition.alus,
            routes: definition.routes,
            children: definition.children,
            checkpoint: Vec::new(),
        }
    }

    pub(crate) fn advance_nested(
        &self,
        updates: Vec<i32>,
        budget: i32,
        new_tick: bool,
    ) -> NestedAdvanceRequest {
        NestedAdvanceRequest {
            owner: self.owner.clone(),
            token: self.token.clone(),
            epoch: self.epoch.clone(),
            updates,
            budget,
            new_tick,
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

pub(crate) trait ResidentTransport {
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String>;
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn open_nested(&mut self, request: &NestedOpenRequest) -> Option<String>;
    fn advance_nested(&mut self, request: &NestedAdvanceRequest) -> Option<Vec<i32>>;
    fn snapshot_nested(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn inspect_nested(&mut self, request: &Request) -> Option<Vec<i32>>;
    fn close(&mut self, request: &CloseRequest) -> Option<bool>;
}

pub(crate) struct GameBus;

impl ResidentTransport for GameBus {
    fn open_inventory(&mut self, request: &InventoryOpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_inventory_open", request)
    }
    fn advance_inventory(&mut self, request: &AdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_advance", request)
    }
    fn snapshot_inventory(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_inventory_snapshot", request)
    }
    fn open_nested(&mut self, request: &NestedOpenRequest) -> Option<String> {
        yog_api::call_export("yog-vlsi", "resident_nested_open", request)
    }
    fn advance_nested(&mut self, request: &NestedAdvanceRequest) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_nested_advance", request)
    }
    fn snapshot_nested(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_nested_snapshot", request)
    }
    fn inspect_nested(&mut self, request: &Request) -> Option<Vec<i32>> {
        yog_api::call_export("yog-vlsi", "resident_nested_inspect", request)
    }
    fn close(&mut self, request: &CloseRequest) -> Option<bool> {
        yog_api::call_export("yog-vlsi", "resident_close", request)
    }
}
