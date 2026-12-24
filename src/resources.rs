//! The six materials a workbench stores and fabricates chips from, what its
//! resource slots take (items and their storage blocks), and what a circuit
//! costs in them.

use crate::chip::CircuitBlock;
use crate::content::Cost;
pub use crate::content::Resource;
use yog_api::yog_ids::kind;

/// An amount of each [`Resource`], in [`Resource::ALL`] order.
pub type Amounts = [u64; 6];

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
fn craft(blocks: &[CircuitBlock]) -> [f64; 6] {
    let mut total = [0.0f64; 6];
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

type CraftSubtotal = [f64; 6];

/// Visit the root and every resolvable child in the billing order. The
/// depth limit also bounds references that point back into their own tree.
fn visit_costs(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
    depth: u32,
    share: f64,
    visit: &mut impl FnMut(u32, f64, CraftSubtotal),
) {
    visit(depth, share, craft(&circuit.blocks));
    if depth < crate::chip::MAX_NESTING {
        for alu in &circuit.alus {
            for (_, meta) in &alu.chips {
                if let Some(inner) = load(&meta.id) {
                    visit_costs(&inner, load, depth + 1, share * PRINT_SHARE, visit);
                }
            }
        }
    }
}

fn add_row(total: &mut CraftSubtotal, share: f64, cost: CraftSubtotal) {
    for (t, x) in total.iter_mut().zip(cost) {
        *t += x * share;
    }
}

fn charged(total: CraftSubtotal) -> Amounts {
    total.map(|units| units.ceil() as u64)
}

/// Fast native preview: open workbenches refresh this regularly.
pub fn circuit_cost(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
) -> Amounts {
    let mut total = [0.0; 6];
    visit_costs(circuit, load, 1, PRINT_SHARE, &mut |_, share, cost| {
        add_row(&mut total, share, cost);
    });
    charged(total)
}

// Bound the temporary quote buffer, not billable design size. Larger
// designs continue in the same order with the streaming Rust calculation.
const MAX_SCRIPT_ROWS: usize = 1024;

#[derive(yog_api::Schema)]
struct QuoteTerms {
    depths: Vec<i32>,
    subtotals: Vec<f64>,
    print_share: f64,
    max_depth: i32,
}

impl QuoteTerms {
    fn new() -> Self {
        Self {
            depths: Vec::new(),
            subtotals: Vec::new(),
            print_share: PRINT_SHARE,
            max_depth: crate::chip::MAX_NESTING as i32,
        }
    }

    fn push(&mut self, depth: u32, cost: CraftSubtotal) {
        self.depths.push(depth as i32);
        self.subtotals.extend(cost);
    }

    /// The script is now compiled into this mod's native library. Move owned
    /// inputs into its generated API, retaining the original terms for fallback.
    fn native_quote(&self) -> Option<Amounts> {
        let rounded: CraftSubtotal = yog_script_native::ys_Calculate(
            self.depths.clone(),
            self.subtotals.clone(),
            self.print_share,
            self.max_depth,
        )
        .try_into()
        .ok()?;
        rounded
            .iter()
            .all(|n| n.is_finite() && *n >= 0.0 && n.fract() == 0.0)
            .then(|| rounded.map(|n| n as u64))
    }

    fn total(&self) -> CraftSubtotal {
        let mut total = [0.0; 6];
        let (rows, remainder) = self.subtotals.as_chunks::<6>();
        debug_assert!(remainder.is_empty());
        for (&depth, &row) in self.depths.iter().zip(rows) {
            add_row(&mut total, PRINT_SHARE.powi(depth), row);
        }
        total
    }
}

/// Authoritative quote on fabrication, not on each watcher refresh.
pub fn fabrication_cost(
    circuit: &crate::chip::CircuitData,
    load: &dyn Fn(&str) -> Option<crate::chip::CircuitData>,
) -> Amounts {
    let mut terms = QuoteTerms::new();
    let mut streamed = None;
    visit_costs(circuit, load, 1, PRINT_SHARE, &mut |depth, share, cost| {
        if let Some(total) = &mut streamed {
            add_row(total, share, cost);
        } else if terms.depths.len() == MAX_SCRIPT_ROWS {
            let mut total = terms.total();
            add_row(&mut total, share, cost);
            streamed = Some(total);
        } else {
            terms.push(depth, cost);
        }
    });
    if let Some(total) = streamed {
        return charged(total);
    }
    terms
        .native_quote()
        .unwrap_or_else(|| charged(terms.total()))
}

/// Adds what `n` of item/block `id` takes in crafting to `total`
/// (`cost.ydef`, down to the resources themselves).
fn add_block(id: &str, n: f64, total: &mut [f64; 6]) {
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
mod tests {
    use super::*;

    #[test]
    fn shortfalls_without_a_script_host_keep_native_behavior() {
        assert_eq!(
            shortfalls(
                [1, 3, 5, u64::MAX, 0, 1 << 63],
                [3, 3, 3, 1, u64::MAX, u64::MAX]
            ),
            [2, 0, 0, 0, u64::MAX, (1 << 63) - 1],
        );
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1_200), "1.2k");
        assert_eq!(compact(15_400), "15k");
        assert_eq!(compact(200_000), "200k");
        assert_eq!(compact(1_500_000), "1.5m");
        assert_eq!(compact(2_000_000_000), "2b");
    }

    #[test]
    fn cost_in_resources() {
        let block = |state: &str| CircuitBlock {
            x: 0,
            y: 0,
            z: 0,
            state: state.into(),
            items: Vec::new(),
            redstone_port: None,
        };
        // Half of crafting, rounded up: 8 dust → 4 redstone; 4 repeaters
        // (3 redstone, 3 stone, ¼ log each) → 6, 6, 1.
        let c = cost(&vec![block("minecraft:redstone_wire"); 8]);
        assert_eq!(c, [4, 0, 0, 0, 0, 0]);
        let c = cost(&vec![block("minecraft:repeater[delay=1]"); 4]);
        assert_eq!(c[Resource::Redstone.index()], 6);
        assert_eq!(c[Resource::Stone.index()], 6);
        assert_eq!(c[Resource::Wood.index()], 1);
    }

    #[test]
    fn any_wood_is_wood() {
        let block = |state: &str| CircuitBlock {
            x: 0,
            y: 0,
            z: 0,
            state: state.into(),
            items: Vec::new(),
            redstone_port: None,
        };
        assert_eq!(
            cost(&[
                block("minecraft:spruce_planks"),
                block("minecraft:cherry_planks")
            ]),
            [0, 0, 0, 0, 1, 0]
        );
        assert_eq!(
            cost(&[
                block("minecraft:stripped_birch_log"),
                block("minecraft:crimson_stem")
            ]),
            [0, 0, 0, 0, 1, 0]
        );
    }

    fn cost_fixture(chip_ids: impl IntoIterator<Item = &'static str>) -> crate::chip::CircuitData {
        use crate::chip::{ChipMeta, CircuitData, SavedAlu};
        use crate::content::Tier;
        let alus = chip_ids
            .into_iter()
            .map(|id| SavedAlu {
                x: 0,
                y: 0,
                z: 0,
                tier: Tier::Wood,
                chips: vec![(
                    0,
                    ChipMeta {
                        id: id.into(),
                        tier: Tier::Wood,
                        name: String::new(),
                        ports: Vec::new(),
                    },
                )],
                wires: Vec::new(),
            })
            .collect();
        let block = CircuitBlock {
            x: 0,
            y: 0,
            z: 0,
            state: "minecraft:redstone_wire".into(),
            items: Vec::new(),
            redstone_port: None,
        };
        CircuitData {
            size: 16,
            blocks: vec![block; 16],
            alus,
            ..Default::default()
        }
    }

    #[test]
    fn native_quote_keeps_the_depth_cutoff_and_skips_missing_chips() {
        let circuit = cost_fixture(["loop", "missing"]);
        let load = |id: &str| (id == "loop").then(|| circuit.clone());
        assert_eq!(
            fabrication_cost(&circuit, &load),
            circuit_cost(&circuit, &load)
        );
        assert_eq!(
            fabrication_cost(&circuit, &load)[Resource::Redstone.index()],
            15
        );
    }

    #[test]
    fn native_quote_rejects_malformed_or_nonfinite_results() {
        let mut terms = QuoteTerms::new();
        terms.push(0, [1.0; 6]);
        assert_eq!(terms.native_quote(), None);
        terms.depths[0] = 1;
        terms.subtotals[0] = f64::INFINITY;
        assert_eq!(terms.native_quote(), None);
        terms.subtotals[0] = 3.0;
        assert_eq!(terms.native_quote(), Some(charged(terms.total())));
    }

    #[test]
    fn large_quote_streams_without_changing_billing() {
        let child = cost_fixture([]);
        let circuit = cost_fixture(std::iter::repeat_n("child", MAX_SCRIPT_ROWS + 1));
        let load = |id: &str| (id == "child").then(|| child.clone());
        assert_eq!(
            fabrication_cost(&circuit, &load),
            circuit_cost(&circuit, &load)
        );
        assert_eq!(
            fabrication_cost(&circuit, &load)[Resource::Redstone.index()],
            8 + 4 * (MAX_SCRIPT_ROWS + 1) as u64
        );
    }

    #[test]
    fn a_chip_in_an_alu_in_the_design_costs_another_half() {
        use crate::chip::{ChipMeta, CircuitData, SavedAlu};
        use crate::content::Tier;
        let block = |state: &str| CircuitBlock {
            x: 0,
            y: 0,
            z: 0,
            state: state.into(),
            items: Vec::new(),
            redstone_port: None,
        };
        // The inner chip: 64 dust — 32 redstone printed alone, 16 inside an ALU.
        let inner = CircuitData {
            size: 16,
            blocks: vec![block("minecraft:redstone_wire"); 64],
            ..Default::default()
        };
        let meta = ChipMeta {
            id: "inner".into(),
            tier: Tier::Wood,
            name: "x".into(),
            ports: Vec::new(),
        };
        let outer = CircuitData {
            size: 16,
            blocks: vec![block("minecraft:redstone_wire"); 8],
            ports: Vec::new(),
            alus: vec![SavedAlu {
                x: 0,
                y: 0,
                z: 0,
                tier: Tier::Wood,
                chips: vec![(0, meta)],
                wires: Vec::new(),
            }],
        };
        let load = |id: &str| (id == "inner").then(|| inner.clone());
        assert_eq!(circuit_cost(&inner, &load)[Resource::Redstone.index()], 32);
        // 8 dust → 4, and the inner 64 → 64 / 4 = 16: 20.
        assert_eq!(circuit_cost(&outer, &load)[Resource::Redstone.index()], 20);
    }
}
