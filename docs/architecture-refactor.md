# Architecture correction: domain ownership and dependency inversion

The migration to Yog Script must not translate each Rust helper into a new type.
The target is a Yog Script mod with a clean composition root, not a second API
alongside a collection of procedural shims.

## Boundaries

| Domain | Owns | Depends on |
|---|---|---|
| cables | channel routing, topology and redstone-port lifecycle | cable transport and world interfaces |
| display | display protocol, register writes and delivery policy | cable transport, GPU and frame delivery interfaces |
| simulation | cell/component state, ECS queries, scheduling, nested execution | storage and clock interfaces |
| board / alu | editing and interaction with the simulation | simulation's public application services |
| compilation | chip compilation, validation and analysis | circuit snapshots, compiled program contract |
| fabrication | recipes, cost and material accounting | inventory/registry interfaces |
| graphics | virtual GPU instructions, register and framebuffer ownership | reusable graphics and UI facilities in the SDK |
| infrastructure | Pipes and Minecraft integration, persistence and host registration | domain ports and SDK; never the reverse |

Use constructor injection, registered by `src/Mod.ys`, and the SDK's one
container. Implementation details and test doubles implement the same domain
interfaces. Do not add a service locator inside domain logic. For hot paths,
use immutable value types and borrowed mutable buffers; compiler-generated
specialization or inlining must preserve allocation and arithmetic semantics.
A reference-bearing class is not a replacement for a cheap vector; conversely
avoid passing mutable application state as batches of primitive arguments.

- Use the SDK's `BlockPos` for integer block coordinates, `Point` when double
  precision world coordinates are needed, and standard vector types for graphics.
  Extend the compiler's support for those value types rather than creating
  per-mod XYZ models.
- Encapsulate bus addressing and transport, display state and protocol
  layout. One cohesive bus adapter should own read, write and refresh, not
  independent classes for single operations. Configuration belongs to the
  service or its domain object, and the caller should not repeat it each tick.
- Preserve ECS storage layout and simulation ordering; merge isolated
  calculation-only service fragments into the system owning their state.
- Promote generally reusable rasterization, mesh, projection and color
  primitives to the appropriate SDK (`yog-graphics`, `yog-gfx`, `yog-ui`),
  with first-class Yog Script abstractions and the same Rust contract.
  The virtual VLSI GPU register protocol remains mod-specific.

## Acceptance

1. Native and JVM code must compile value-object parameters and interfaces,
   including constructor injection through the real DI container. Verify
   both implementations, borrowed values, errors and lifetime behavior.
2. Refactor cable/display first, delete replaced authored code and test
   the complete historical Pipes frame sequence (including failures, missing
   providers, channel bounds and ordering). No compatibility proxy class.
3. Move reusable graphics, with pixel/depth parity and allocation tests.
4. Refactor simulation systems, board and compilation incrementally. Preserve
   all persistence, public content IDs and real-world integration behavior.
5. Measure the architecture, not just file count. Audit signatures, domain
   dependency direction, unnecessary static helpers and real interface-based
   tests. Avoid creating a model merely to group arbitrary arguments.
