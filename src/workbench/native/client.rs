//! Transport for the generated Workbench view. The script owns editing and
//! presentation; this adapter retains the authoritative packet target.
use super::{
    BIND_CHANNEL, BenchId, BenchState, BlueprintView, REQUEST_CHANNEL, Request, SessionRequest,
};
use crate::{content::Tier, designs, resources::Resource};
use yog_api::{Schema, sync::Mutex};

#[derive(Default)]
struct ClientSession {
    generation: Option<u64>,
    target: Option<(BenchId, u64)>,
}

impl ClientSession {
    fn accepts(&self, state: &BenchState) -> bool {
        state.session != 0
            && self.generation == Some(state.generation)
            && self
                .target
                .as_ref()
                .is_none_or(|(bench, session)| *session == state.session && *bench == state.bench)
    }

    fn request(&self, command: Command) -> Option<SessionRequest> {
        let (bench, session) = self.target.as_ref()?;
        if self.generation != Some(command.generation) || *session != command.session {
            return None;
        }
        let request = match command.action {
            0 => Request::Create {
                bench: bench.clone(),
                name: command.name,
                tier: *Tier::ALL.get(usize::try_from(command.tier).ok()?)?,
                design: match command.template {
                    0 => None,
                    index => Some(
                        designs::all()
                            .get(usize::try_from(index.checked_sub(1)?).ok()?)?
                            .name
                            .clone(),
                    ),
                },
            },
            1 => Request::Edit {
                bench: bench.clone(),
            },
            2 => Request::Fabricate {
                bench: bench.clone(),
            },
            _ => return None,
        };
        Some(SessionRequest {
            session: *session,
            generation: command.generation,
            request,
        })
    }
}

static CLIENT: Mutex<ClientSession> = Mutex::new(ClientSession {
    generation: None,
    target: None,
});

#[derive(Schema)]
struct MaterialState {
    name: String,
    inputs: String,
    stored: u64,
    required: u64,
    unit: u64,
}

#[derive(Schema)]
struct Load {
    snapshot: Snapshot,
}

#[derive(Schema)]
struct Snapshot {
    generation: u64,
    session: u64,
    blueprint_state: i32,
    design_name: String,
    design_tier: String,
    ports: i32,
    blocks: i32,
    chip_free: bool,
    materials: Vec<MaterialState>,
    tiers: Vec<String>,
    templates: Vec<String>,
}

impl Snapshot {
    fn from_state(state: &BenchState) -> Self {
        let (blueprint_state, design_name, design_tier, ports, blocks, required) =
            match &state.blueprint {
                BlueprintView::None => (0, String::new(), String::new(), 0, 0, Default::default()),
                BlueprintView::Blank => (1, String::new(), String::new(), 0, 0, Default::default()),
                BlueprintView::Design {
                    name,
                    tier,
                    ports,
                    blocks,
                    cost,
                } => (
                    2,
                    name.clone(),
                    tier.name(),
                    i32::try_from(*ports).unwrap_or(i32::MAX),
                    i32::try_from(*blocks).unwrap_or(i32::MAX),
                    *cost,
                ),
            };
        Self {
            generation: state.generation,
            session: state.session,
            blueprint_state,
            design_name,
            design_tier,
            ports,
            blocks,
            chip_free: state.chip_free,
            materials: Resource::ALL
                .into_iter()
                .map(|r| MaterialState {
                    name: r.name(),
                    inputs: inputs(r),
                    stored: state.stored[r.index()],
                    required: required[r.index()],
                    unit: r.unit().max(1),
                })
                .collect(),
            tiers: Tier::ALL.into_iter().map(|tier| tier.name()).collect(),
            templates: designs::all()
                .iter()
                .map(|design| design.name.clone())
                .collect(),
        }
    }
}

fn inputs(resource: Resource) -> String {
    resource
        .inputs()
        .iter()
        .map(|(id, units)| {
            let name = match id.strip_prefix('#') {
                Some(tag) => yog_api::tag_name(yog_api::yog_ids::kind::ITEM, tag),
                None => crate::resources::item_name(id),
            };
            match units {
                1 => name,
                n => format!("{name} ×{n}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Schema)]
pub struct Command {
    generation: u64,
    session: u64,
    action: i32,
    name: String,
    tier: i32,
    template: i32,
}

pub(super) fn apply(state: BenchState) {
    if !CLIENT.lock().accepts(&state) {
        return;
    }
    let load = Load {
        snapshot: Snapshot::from_state(&state),
    };
    if yog_api::call_export("yog-vlsi", "workbench_load", &load) == Some(true) {
        let mut client = CLIENT.lock();
        if client.accepts(&state) {
            client.target = Some((state.bench, state.session));
        }
    }
}

// Authored [Service] calls use a positional argument record even for one
// parameter. Keep that wire envelope at the native boundary only.
#[derive(Schema)]
pub struct BeginRequest {
    generation: u64,
}

#[derive(Schema)]
pub struct SendRequest {
    command: Command,
}

#[yog_api::yog_export]
pub fn workbench_begin(request: BeginRequest) -> bool {
    let generation = request.generation;
    *CLIENT.lock() = ClientSession {
        generation: Some(generation),
        target: None,
    };
    yog_api::event::net::send_to_server(BIND_CHANNEL, yog_api::yog_data::to_bytes(&generation))
}

#[yog_api::yog_export]
pub fn workbench_end() -> bool {
    *CLIENT.lock() = ClientSession::default();
    true
}

#[yog_api::yog_export]
pub fn workbench_send(request: SendRequest) -> bool {
    let request = CLIENT.lock().request(request.command);
    request.is_some_and(|request| {
        yog_api::event::net::send_to_server(REQUEST_CHANNEL, yog_api::yog_data::to_bytes(&request))
    })
}

#[cfg(test)]
mod tests;
