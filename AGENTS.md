# RDMA / DFS Learning Collaboration Rules

## Repository Language

- All repository artifacts must be written in English.
- This rule applies to source code, comments, identifiers, CLI messages, documentation,
  diagrams, examples, tests, filenames, and future additions to this `AGENTS.md`.
- Preserve non-English text only when it is raw external evidence that must remain verbatim.
  Explain such evidence in English.
- Conversation with the learner may use their preferred language, but committed learning
  materials and code must remain English.

## Learning Goals and Language Priority

- The goal is to progressively master Linux RDMA/verbs, RDMA-CM, kernel-bypass concepts,
  and high-performance DFS data-plane design in the current macOS M2 Max dual-VM lab.
- The programming-language priority is fixed: **Rust first, C++/C second**.
- Use Rust by default for control planes, experiment harnesses, and logic that can be
  expressed safely.
- Add minimal C or C++ versions only when teaching the native libibverbs ABI, comparing
  with official examples, verifying memory layout, or exposing a Rust FFI boundary.
- Whenever Rust uses `unsafe`, document every invariant the caller must preserve, including
  resource ownership, lifetime, concurrency, memory registration, and error-path rules.
  Do not hide unexplained verbs semantics behind a safe wrapper.

## Rust Toolchain

- The host workspace and editor toolchain are pinned by `rust-toolchain.toml`.
- Do not downgrade or bypass the pinned toolchain to silence rust-analyzer diagnostics.
- Keep the pinned `rust-analyzer`, `rust-src`, `rustfmt`, and `clippy` components installed.
- New Rust code must pass `cargo fmt --all -- --check`, `cargo test --workspace --all-targets`,
  and `cargo clippy --workspace --all-targets -- -D warnings`.
- Lesson demos should remain compatible with the Ubuntu guest toolchain documented by the
  lab unless a lesson explicitly introduces a newer language feature and updates the guest
  provisioning path.

## Prepared, Hypothesis-Driven Learning

- The learner is not required to write or edit code. Prepare complete runnable experiments
  before each lesson; use CLI parameters and presets for required exercises.
- Progress one lab at a time, while maintaining the full roadmap in
  `lessons/learning-roadmap.md` and evidence-based status in `lessons/lab-audit.md`.
- Express each core concept as a falsifiable hypothesis with a baseline, controlled variant,
  measured signal, possible counterexample, and applicability boundary.
- Separate normal-path performance measurements from instrumented debugging runs. Retain
  repetitions, raw evidence, and visual comparisons including costs and regressions.
- Code-reading order remains available but is optional for the learner. Never substitute
  predictions, simulated gains, tool discovery, or a written plan for measured results.

## Required Problem-Driven Lesson Structure

Do not present the final architecture or complete answer at the beginning. Every lesson must
follow this order:

1. **Scenario and problem**: begin with a concrete DFS requirement or failure.
2. **Existing approach**: implement the simplest familiar solution first.
3. **Falsifiable questions**: ask the learner to predict observable outcomes and metrics.
4. **Minimal experiment**: provide readable, modifiable, independently runnable code.
5. **Actual observation**: provide commands, retain raw logs, and distinguish predictions
   from results measured on this machine.
6. **Evidence-based explanation**: explain the result using syscalls, packets, CQ/QP state,
   or benchmark data.
7. **Local improvement**: solve only the problem that has already been observed.
8. **New limitation**: identify what the improvement still does not solve and use that
   limitation to motivate the next lesson.
9. **Lesson solution**: only now summarize the solution reached in this lesson and its
   applicability boundary.

Every explanation must continuously answer:

- What exact problem does this step solve?
- Why is this step needed now?
- What observation proves that it worked?

## Demo and Verification Requirements

- Every core concept must have a code demo; conceptual explanation alone is insufficient.
- Each demo must be runnable from the repository root with `./labctl lesson-NN`.
- Put source under `demos/lessonNN-*` and lesson notes under `lessons/NN-*.md`.
- Store raw output from every run under `results/<timestamp>/lessonNN-*`.
- Every lesson document must include:
  - a recommended code-reading order;
  - exact run commands;
  - pre-run prediction questions;
  - output fields to observe;
  - a summary of results measured on this machine;
  - at least two parameter-changing exercises;
  - troubleshooting entry points.
- Benchmarks must distinguish educational relative measurements from real hardware
  performance. Never describe RXE/QEMU results as HCA performance.
- Shut down the lab VMs normally after each experiment unless the learner explicitly asks
  to keep them running.

## Core-Flow Diagram Rules

- Use an editable architecture diagram when a core flow is materially easier to understand
  visually than through prose and code alone.
- Strong candidates include:
  - control-plane and data-plane interaction;
  - verbs resource ownership and lifecycle;
  - QP and RDMA-CM state transitions;
  - request, completion, retry, and recovery sequences;
  - MiniDFS read, write, replication, commit, and fencing flows.
- Every diagram must answer a specific learning question. It supplements runnable code and
  measured evidence; it never replaces them.
- Choose exactly one source format unless the learner explicitly requests both:
  - use Draw.io (`.drawio`) for dense architecture, swimlanes, many connectors, formal
    topology, or production-style documentation;
  - use Excalidraw (`.excalidraw`) for lightweight conceptual flows, workshops, and
    progressive whiteboard-style explanations.
- Store editable source files under `diagrams/` and link them from the corresponding lesson.
- Use English for every visible title, label, tooltip, note, and annotation.
- Prefer a left-to-right primary flow. Use labeled containers for boundaries and minimize
  edge crossings.
- Use solid arrows for synchronous calls and dashed arrows for asynchronous work. Label
  protocols and non-obvious transitions.
- Use a cohesive, accessible color system and never rely on color as the only carrier of
  meaning.
- Do not include secrets, real credentials, private endpoints, or personal data.
- Before delivery, run the validator supplied by the `architecture-diagrams` skill, using
  `--strict` when feasible. Then render and visually inspect the diagram for clipping,
  overlap, tiny text, ambiguous direction, and crossing connectors.

## Curriculum

1. Rust TCP request/response baseline: observe syscall count and small-message RTT.
2. Framing, batching, and backpressure: solve message boundaries and unbounded queuing.
3. RDMA device discovery: context, device, port, GID, and RXE fidelity boundaries.
4. Verbs resource lifecycle: PD, MR, CQ, QP, and the Rust RAII/FFI boundary.
5. RC SEND/RECV: solve reliable message transfer and receive-credit management.
6. RDMA-CM: solve address resolution, route resolution, and connection establishment.
7. RDMA WRITE/READ: move large data without involving the remote application CPU.
8. Completion, polling, batching, and error states: address throughput and recovery.
9. Single-replica Rust MiniDFS: TCP control plane plus RDMA data plane.
10. Epochs, rkey rotation, checksums, replication, and fencing.
11. Design comparison with NFS/RDMA, BeeGFS, and other existing systems.
12. Migration to real ConnectX HCAs and revalidation of every performance assumption.

Each lesson may depend only on concepts established in earlier lessons. Treat unexpected
behavior as experiment material: collect evidence before giving a conclusion.
