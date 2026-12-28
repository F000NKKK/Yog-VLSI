//! The six materials a workbench stores and fabricates chips from, what its
//! resource slots take (items and their storage blocks), and what a circuit
//! costs in them.

use crate::chip::CircuitBlock;
use crate::content::Cost;
pub use crate::content::Resource;
use yog_api::yog_ids::kind;
use yog_script_native::YsFabricationBill;

/// Number of materials in the authored billing model and resource catalog.
const MATERIAL_COUNT: usize = YsFabricationBill::k_MaterialCount as usize;
// Reject catalog changes that would silently charge a different material.
const _: () = assert!(matches!(
    Resource::ALL,
    [
        Resource::Redstone,
        Resource::Iron,
        Resource::Gold,
        Resource::Quartz,
        Resource::Wood,
        Resource::Stone
    ]
));

/// An amount of each [`Resource`], in [`Resource::ALL`] order.
pub type Amounts = [u64; MATERIAL_COUNT];

#[derive(yog_api::Schema)]
struct FabricationBalances {
    // The signed wire primitives preserve all bits for Java's record codec.
    stored: [i64; 6],
    cost: [i64; 6],
}

/// What is still needed before the workbench can fabricate a chip.
pub fn shortfalls(stored: Amounts, cost: Amounts) -> Amounts {
    let balances = FabricationBalances {
        stored: stored.map(|n| n as i64),
        cost: cost.map(|n| n as i64),
    };
    yog_api::call_export::<_, [i64; 6]>("yog-vlsi", "fabrication_shortfalls", &balances)
        // A bad reply cannot authorize spending materials the host lacks.
        .filter(|missing| (0..missing.len()).all(|i| (missing[i] == 0) == (stored[i] >= cost[i])))
        .map_or_else(
            // A headless/native-only host and the brief reload interval have
            // no script provider. Keep exactly the same material rule there.
            || std::array::from_fn(|i| cost[i].saturating_sub(stored[i])),
            |result| result.map(|n| n as u64),
        )
}

impl Resource {
    /// The workbench slot it's fed through (1–6; 0 is the chip, 7 the blueprint).
    pub fn slot(self) -> u32 {
        self.index() as u32 + 1
    }

    /// Units `item` is worth in this resource's slot, if it takes it (an
    /// input is an item or `#` a tag of them).
    pub fn units_of(self, item: &str) -> Option<u64> {
        self.inputs()
            .iter()
            .find(|(input, _)| match input.strip_prefix('#') {
                Some(tag) => yog_api::event::tag::has_item(item, tag),
                None => *input == item,
            })
            .map(|(_, n)| *n)
    }

    /// `units` of it for people, in whole pieces of it (an ingot, not a
    /// nugget): `2`, `2.3`, `1.5k`.
    pub fn shown(self, units: u64) -> String {
        let unit = self.unit().max(1);
        let whole = units / unit;
        let tenth = units % unit * 10 / unit;
        if whole < 10 && tenth > 0 {
            format!("{whole}.{tenth}")
        } else {
            compact(whole)
        }
    }

    /// Whether `id` is this resource itself in a design.
    fn is(self, id: &str) -> bool {
        self.base().iter().any(|p| fits(p, id))
    }
}

/// Whether `id` is `pattern` — `*` in it any run of letters.
fn fits(pattern: &str, id: &str) -> bool {
    match pattern.split_once('*') {
        Some((pre, post)) => {
            id.len() >= pre.len() + post.len() && id.starts_with(pre) && id.ends_with(post)
        }
        None => pattern == id,
    }
}

/// The game's name for one of the resources' inputs.
pub fn item_name(id: &str) -> String {
    let path = yog_api::yog_ids::game_path(id).unwrap_or(id);
    let block = path.ends_with("_block") || path == "cobblestone";
    let kind = if block { kind::BLOCK } else { kind::ITEM };
    yog_api::tr(&yog_api::yog_ids::lang_key(kind, id))
}

/// `n` short: `999`, `1.2k`, `15k`, `1.5m`, `2b`, `3t`.
pub fn compact(n: u64) -> String {
    const UNITS: [(u64, &str); 4] = [
        (1_000_000_000_000, "t"),
        (1_000_000_000, "b"),
        (1_000_000, "m"),
        (1_000, "k"),
    ];
    for (size, unit) in UNITS {
        if n >= size {
            let whole = n / size;
            let tenth = n % size * 10 / size;
            return if whole < 10 && tenth > 0 {
                format!("{whole}.{tenth}{unit}")
            } else {
                format!("{whole}{unit}")
            };
        }
    }
    n.to_string()
}

/// The share of a block's crafting cost fabricating it costs — and again
/// for every level an ALU nests it deeper (a chip in an ALU in the design
/// costs half of a half).
pub const PRINT_SHARE: f64 = 1.0 / 2.0;

/// What crafting `blocks` takes, in resources (unrounded).
fn craft(blocks: &[CircuitBlock]) -> CraftSubtotal {
    let mut total = [0.0f64; MATERIAL_COUNT];
    for b in blocks {
        add_block(b.id(), 1.0, &mut total);
    }
    total
}

/// What fabricating `blocks` costs: [`PRINT_SHARE`] of crafting them, rounded up.
#[cfg(test)]
fn cost(blocks: &[CircuitBlock]) -> Amounts {
    craft(blocks).map(|units| (units * PRINT_SHARE).ceil() as u64)
}

type CraftSubtotal = [f64; MATERIAL_COUNT];

/// Visit the root and every resolvable child in the billing order. The
/// depth limit also bounds references that point back into their own tree.
fn visit_costs(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
    depth: u32,
    share: f64,
    bill: &mut YsFabricationBill,
) {
    let subtotal = craft(&circuit.blocks);
    let added = bill.ys_Add(share, &subtotal, 0);
    debug_assert!(added, "fixed catalog row must fit the bill");
    if depth < crate::chip::MAX_NESTING {
        for alu in &circuit.alus {
            for (_, meta) in &alu.chips {
                if let Some(inner) = load(&meta.id) {
                    visit_costs(&inner, load, depth + 1, share * PRINT_SHARE, bill);
                }
            }
        }
    }
}

/// The same streaming model serves previews and authoritative fabrication.
/// Only the Rust host resolves game recipes and persisted nested circuits.
pub fn circuit_cost(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
) -> Amounts {
    let mut bill = YsFabricationBill::new();
    visit_costs(circuit, load, 1, PRINT_SHARE, &mut bill);
    let mut rounded = [0.0; MATERIAL_COUNT];
    bill.ys_WriteRounded(&mut rounded);
    rounded.map(|units| units as u64)
}

/// Authoritative quote on fabrication, using the same model as a preview.
pub fn fabrication_cost(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
) -> Amounts {
    circuit_cost(circuit, load)
}

/// Adds what `n` of item/block `id` takes in crafting to `total`
/// (`cost.ydef`, down to the resources themselves).
fn add_block(id: &str, n: f64, total: &mut CraftSubtotal) {
    if let Some(r) = Resource::ALL.into_iter().find(|r| r.is(id)) {
        total[r.index()] += n * r.unit() as f64;
    } else if let Some(c) = Cost::ALL
        .into_iter()
        .find(|c| c.of().iter().any(|p| fits(p, id)))
    {
        for (what, k) in c.takes() {
            add_block(what, n * k, total);
        }
    } else {
        // Anything else: a block of stone.
        total[Resource::Stone.index()] += n;
    }
}

#[cfg(test)]
#[path = "../Tests/resources_tests.rs"]
mod tests;
