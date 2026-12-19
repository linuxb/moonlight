# Existing Lab Audit

Audit date: 2026-10-14 (Asia/Singapore). Scope: repository source, available raw evidence,
new Lab 01 comparison suite, host checks, and guest execution. No learner comprehension
has been assumed. This directory is not currently a Git repository.

## Verdict against the learner's goal

| Area | Before this change | Current verdict / remaining gap |
|---|---|---|
| Prepared code | Only Lab 01 Rust echo exists | Lab 01 variants prepared; Labs 02–12 planned, not implemented |
| No required hand coding | NODELAY exercise asked for a source edit | Exercises now use parameters; optional code reading retained |
| Falsifiable hypotheses | Prediction questions but no explicit verdicts | Lab 01 has hypothesis IDs, counterexamples and measured verdicts |
| Controlled optimization | One baseline per invocation | Same-size split/coalesced A/B; payload case; three repeats, alternating order |
| Performance | Aggregate RTT and throughput | Individual RTT samples, per-run summaries, median and range |
| Low-level evidence | strace client counts | Per-case separate strace, frame accounting, device/route environment; packet and CPU evidence remain absent |
| Intuitive visualization | None | Offline measured latency/throughput/syscall charts and empirical CDF with evidence links |
| Provenance | Historical dates and some unavailable directories | New source/toolchain/kernel/resource metadata; raw results retained locally |
| Error handling and cleanup | Guest timeouts; lesson required manual stop | Lesson EXIT trap stops guests on failure/success; client I/O deadlines; shutdown failure reported |
| Lesson notes | Missing troubleshooting; omitted current comparison | Nine-stage lesson with measured results, optional reading, parameter exercises and troubleshooting |
| Whole roadmap | Ten-row table, despite twelve items in AGENTS.md | Twelve detailed lab plans plus explicit implementation states |

**Lab 01 is experiment ready for its TCP/syscall hypotheses.** It does not yet establish
packet-level causality or CPU savings. H01.4 (NODELAY=false) remains a learner exercise,
not a measured claim. Labs 02–12 are planned and must pass their own delivery gates.

## Current measured evidence

Default execution: `./labctl lesson-01`.
Evidence directory: `results/20261014-002354-51176/`.

- Nine successful timing runs: three cases × three repeats, 10,000 samples each.
- Nine separate strace runs of 1,000 requests each, warmup zero.
- Nine server totals matched 11,200 frames; 90,000 timing samples exported and counted.
- Coalesced client socket calls/op: 3 vs split 4.
- Median throughput: coalesced 1864.97 vs split 1390.15 ops/s, +34.2% in this suite.
- Median p50: coalesced 531.791 vs split 723.834 µs, approximately -26.5%.
- 4 KiB split median p50: 727.083 µs; 64 B split median p50: 723.834 µs.
- Host Rust remains pinned at 1.97.0; both guests built the new source with Rust 1.75.0.
- Both guests were stopped at entry, started for the experiment, and shut down normally.
  Post-run `./labctl status` reported both stopped.

Performance numbers describe guest TCP over QEMU/virtio/socket, not physical HCA behavior.
The matching cases changed the write mode on both client and server; individual endpoint
contributions are not isolated. Run ranges are not confidence intervals.

## Existing supporting commands

| Command | What exists | Why it is not yet a complete hypothesis-driven lab |
|---|---|---|
| verify | Ping, ibv_devinfo and rping orchestration | No controlled failure matrix or visual report; not re-run in this audit |
| bench | iperf3 and WRITE bw/lat perftest | Unlike workloads and timing definitions; cannot directly infer TCP-vs-RDMA gain; not re-run here |
| nfs-up / nfs-bench | Sequential transport selection and fio JSON | One sequential-write workload, no repeats/CPU/tail report; not re-run here |
| lesson-02 … lesson-12 | No implementation directories or command handlers | Roadmap is a plan, not execution evidence |

Some README historical result directories are absent from the current workspace. The
retained Lesson 01 files under `results/20260729-234133/` and `results/20260730-000244/`
are inspectable historical evidence; other old claims must be revalidated before reuse.
The new comparison must not use a July baseline as its matched control.

## Verification and delivery boundary

Host checks: `cargo fmt --all -- --check`, `cargo test --workspace --all-targets`,
`cargo clippy --workspace --all-targets -- -D warnings`, and `bash -n labctl`.
The Rust test target currently contains no unit tests; the successful real guest suite
provides protocol/parameter validation, not exhaustive fault coverage.
The report builder validates complete case/repeat sets, consistent case parameters,
frame totals and exported sample counts. Incomplete evidence must cause report failure.

Next implementation is Lab 02 after Lab 01 discussion, following
[the planning document](./learning-roadmap.md). Any completion status must cite an actual
successful run, report, correctness evidence and cleanup check.

Additional delivery checks: the generated report was rendered and visually inspected at
1100 px and 390 px widths. It contained nine result rows and no page-level horizontal
overflow at 390 px. Rebuilding from saved evidence passed; attempting to build a comparison
report from legacy single-baseline logs correctly failed. Post-experiment host checks found
no listeners on lab ports 2222, 2223 or 19000, a default route via en0, and successful HTTPS
access to the Linux kernel documentation. Host routes, DNS, VPN/TUN and proxy configuration
were not changed by this work; a pre/post network-state equivalence comparison was not
collected and is not claimed.
