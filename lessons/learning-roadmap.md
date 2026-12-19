# Hypothesis-Driven RDMA / DFS Learning Roadmap

## Learning contract

The learner runs prepared experiments, predicts outcomes, changes documented parameters,
and interprets evidence. Writing or repairing code is not a prerequisite. The assistant
prepares complete runnable Rust implementations, experiment presets, fault injection,
collectors, reports, and troubleshooting paths before teaching each lab. Code reading is
optional and follows observation; every lesson still supplies a recommended reading order.

Progress one lab at a time. Do not present the final MiniDFS solution before the problems
that motivate it. The roadmap describes questions and planned experiments, not established
results or an architecture to memorize. Negative and inconclusive results are valid learning
outcomes. An optimization does not have to win to make the lab successful.

## Where we are

| Lab | Focus | State |
|---|---|---|
| 01 | TCP request/response, write coalescing, payload cost | Experiment ready; three-repeat guest suite verified; see audit |
| 02 | Stream framing, request batching, bounded backpressure | Planned; implementation is next after Lab 01 discussion |
| 03 | RDMA device, port, GID, and path discovery | Planned; existing verification tools are supporting material |
| 04 | Verbs ownership, registration cost, resource reuse | Planned |
| 05 | RC SEND/RECV and receive credits | Planned |
| 06 | RDMA-CM connection events and failure boundaries | Planned; existing rping is supporting material |
| 07 | One-sided WRITE/READ and completion meaning | Planned |
| 08 | CQ polling, notification, batching, recovery | Planned |
| 09 | Single-replica MiniDFS end-to-end data path | Planned |
| 10 | Epochs, checksums, replication, fencing | Planned |
| 11 | Fair comparisons with existing file systems | Planned; existing NFS scripts are supporting material |
| 12 | Revalidation on physical HCAs | Planned; requires two physical Linux hosts with HCAs |

Only Lab 01 currently has a lesson-specific executable command. Commands for Labs 02–12
below are delivery targets and must not be described as runnable until implemented.

## How each learning session works

1. Start from a concrete DFS requirement or observed failure.
2. Run the simplest prepared baseline first.
3. Record a prediction for each hypothesis: direction, observable signal, and a possible
   counterexample. A sentence is enough; no code is needed.
4. Run the minimal experiment and retain raw observations.
5. Compare timing with independent protocol or OS evidence. Explain contradictions first.
6. Unlock the prepared local improvement only after observing the baseline limitation.
7. Repeat with one changed parameter; identify what the improvement still cannot solve.
8. Summarize the lesson solution and decide whether the evidence supports moving on.

Assistant acceptance and learner understanding are separate gates: a runnable suite may be
ready before the learner has interpreted it. Do not automatically skip to the next lesson
because a command exited successfully.

## Shared experiment and evidence contract

Every delivered lab provides `./labctl lesson-NN`, source under `demos/lessonNN-*`, notes
under `lessons/NN-*.md`, and output under `results/<timestamp>/lessonNN-*`. Defaults must
finish in a bounded time, retain errors, and shut the VMs down normally on success or failure.
Hardware-dependent tools must report unsupported capabilities rather than invent values.

- **Configuration:** record source hash, guest kernel/toolchain, VM resources, backend,
  message size, warmup, sample count, queue depth, repetitions, seed, and case order.
- **Correctness:** check sequence IDs, byte counts, checksums, final state, and expected
  error classes before accepting performance results.
- **Comparison:** hold workload and correctness semantics constant. Vary one factor at a
  time. Use at least three independent runs, alternate A/B order, and show individual runs.
  Use five or more runs for a noisy result; do not hide regressions or outliers.
- **Timing:** measure the normal path without strace, tcpdump, or heavy tracing. Collect
  diagnostic evidence separately under the same configuration. Explicitly identify any
  tracing overhead. Measure startup separately from steady state.
- **Metrics:** report throughput, p50/p95/p99/max and sample count. Add process/system CPU,
  context switches, queue occupancy, errors and retries when relevant; label unsupported
  metrics. Distinguish application bytes from wire bytes and RTT from one-way latency.
- **Visualization:** generate an offline report from raw data, with units, baseline,
  per-run spread, direction of benefit, and raw-evidence links. Distinguish measured charts
  from schematic diagrams. Never draw unmeasured gains.
- **Hypothesis verdict:** use supported, contradicted, or inconclusive. The verdict states
  the tested workload and boundary; it is not a universal performance claim.
- **Improvement:** show both benefit and cost. Do not claim CPU savings solely from lower
  syscall counts, packet savings solely from fewer writes, or durability from a CQE.
- **Fidelity:** RXE/QEMU can support functional and relative observations. DMA/offload,
  doorbells, PCIe, hardware kernel bypass and HCA performance remain unmeasured until Lab 12.

For core flows, ship one editable Draw.io or Excalidraw diagram when it materially answers
a learning question. Validate and visually inspect it before delivery. This planning
release does not claim that future diagrams or experiments already exist.

## Stage A — Establish costs and exhaust simple TCP improvements

### Lab 01 — What does a small remote metadata access cost?

**Scenario and familiar approach:** a client asks one storage node for a small metadata
item. Begin with a persistent TCP echo connection and separate length/payload writes.

**Hypotheses to test:**

- H01.1: strict ping-pong requires multiple client socket syscalls per logical access.
  Count send/receive calls, normalized by completed requests; short I/O can increase counts.
- H01.2: coalescing header and payload reduces send calls and may improve RTT. Reject the
  performance hypothesis if the repeated timing fails to improve; fewer calls alone is not
  sufficient. The extra user-space copy is included in the optimized case.
- H01.3: increasing payload from 64 B to 4 KiB does not necessarily multiply RTT by 64.
  Compare latency and application throughput at constant rounds and connection semantics.
- H01.4: disabling TCP_NODELAY changes split-write behavior under this workload. Test via
  a CLI/environment switch; do not require a source edit or assume a fixed delay.

**Prepared cases:** split vs coalesced at the same payload; split at 4 KiB; a separate
parameter exercise toggles client NODELAY while the server keeps NODELAY enabled.

**Run:** `./labctl lesson-01`. Use `RDMA_LAB_LESSON01_PAYLOAD`,
`RDMA_LAB_LESSON01_ROUNDS`, `RDMA_LAB_LESSON01_REPEATS`, and
`RDMA_LAB_LESSON01_NODELAY`; defaults are 64 B, 10,000 rounds, three repeats, and true.

**Evidence and views:** echo validation, frame accounting, per-request RTT CSV, untraced
throughput and latency, separate strace summary, environment/source hashes, median/range
charts and empirical RTT CDF. Packet-level causality is a later collector, not inferred
from syscall counts.

**Acceptance:** all responses and total frames match; all cases complete; report links
resolve; performance and traced results are separate; both VMs stop. A stable RTT win is
not required. Optional reading: `write_frame`, `read_frame`, `round_trip`, `run_client`.

**Exercises:** change payload to 256 B; increase repeats to five; toggle NODELAY with fewer
rounds and state why the asymmetric endpoint setting limits the conclusion.

**Remaining limitation:** one outstanding request cannot amortize per-request overhead or
explain slow-reader memory growth. This motivates Lab 02.

### Lab 02 — Can batching help without losing boundaries or bounded memory?

**Scenario / baseline:** a DFS client issues many independent metadata requests; a slow
server creates a growing queue. Supply naive chunk-based parsing and an unbounded producer
as isolated bounded-duration negative controls, never as the correct implementation.

**Hypotheses:** H02.1, forced splitting/coalescing breaks a parser that equates reads with
messages; length framing preserves sequence/payload correctness. H02.2, batches of 1/4/16/64
amortize sends but can increase first-request latency. H02.3, a bounded queue constrains
memory and propagates producer wait when server service time exceeds arrival capacity.

**Prepared code / delivery:** `demos/lesson02-framing-batching`, `./labctl lesson-02` with
presets for correctness, batching, and overload. Teach batching before adding concurrency.
The runner caps requests and memory even for the negative control.

**Evidence:** bytes fed to parser vs frames decoded; syscall counts; per-request enqueue,
send and response timestamps; producer-block time; queue high-water mark and process RSS.
Use identical arrival rate, payload, service delay and correctness semantics for A/B.

**Views / acceptance:** framing event strip, throughput vs batch size, latency CDF, queue
and RSS time series. Zero frame errors for the corrected parser; measured queue never exceeds
its configured capacity; overload terminates; show throughput benefit and waiting cost.

**Exercises / reading / diagnosis:** batch 4 vs 32; server delay 0 vs 2 ms; queue capacity
8 vs 128. Read decoder, batch writer, bounded producer. Diagnose partial headers, queue
stalls and timer flush behavior. No result is measured yet.

**Next limitation:** improved sockets still involve the TCP path on both applications.

## Stage B — Establish RDMA behavior before claiming optimization

### Lab 03 — Does an RDMA device entry imply a working path?

**Scenario / baseline:** TCP works, but an RDMA application cannot connect. Start with
IP connectivity and the existing read-only device checks.

**Hypotheses:** H03.1, a present device can have an unusable port/path; device existence is
not end-to-end readiness. H03.2, the selected GID and netdev must correspond to the intended
guest data network. H03.3, RXE exposes verbs behavior without establishing HCA offload.

**Delivery:** Rust sysfs inspector under `demos/lesson03-device-discovery`; command
`./labctl lesson-03`. Prepared fault cases use a missing device selection and an isolated
guest data-link down/up sequence with a restoration trap; never alter host routes/TUN.

**Evidence / views:** `ip route get`, sysfs device/port/GID mappings, `rdma link`,
`ibv_devinfo`, bidirectional IP checks and a known-good protocol probe. Show a device-to-
port-to-GID-to-netdev mapping and pass/fail timeline, not an optimization speedup chart.

**Acceptance / exercises:** capture the failed boundary and restored success on both
nodes. Choose wrong device vs correct device; choose wrong data address vs correct address.
Read sysfs traversal then path validation. Diagnosis begins with link, route, GID and module
state. No result is measured yet; rping is a black-box probe until Lab 06.

**Next limitation:** discovery does not explain resource ownership or memory registration.

### Lab 04 — What does registration cost, and when is reuse valid?

**Scenario / baseline:** repeated data access creates fresh verbs resources and registers
buffers for every operation. First run a resource lifecycle demo without networking.

**Hypotheses:** H04.1, registration/creation has a measurable startup cost distinct from
steady-state transfer. H04.2, reuse avoids repeated setup but retains resources and pins
memory; it does not make ownership constraints disappear. H04.3, failed partial construction
can unwind without live-object leaks.

**Delivery:** `demos/lesson04-verbs-lifecycle`, `./labctl lesson-04`; Rust plus a minimal C
ABI boundary only if needed. All unsafe invariants document ownership, lifetime, concurrency,
registration, in-flight operations and error cleanup. No undefined-behavior negative demo.

**Evidence / views:** creation/destruction logs with IDs, return codes, registration size
and time, resource snapshots, failure injection after each construction stage. Editable
ownership DAG plus setup-latency distribution and live-resource count over time.

**Acceptance / exercises:** every injected failure leaves the baseline resource count;
valid destruction order; no buffer released while registered or in flight. Change registered
size 4 KiB vs 4 MiB; reuse count 1 vs 1,000. Read FFI layout, constructors, destructors.
Diagnose memlock limits and nonzero verbs return codes. No result is measured yet.

**Next limitation:** correct resources still do not transfer messages or manage receive credits.

### Lab 05 — Why can a reliable SEND stop making progress?

**Scenario / baseline:** one producer sends control messages using RC SEND/RECV with a
small preposted receive pool.

**Hypotheses:** H05.1, insufficient receive credits cause stalls/retries or eventual errors
under configured retry/time limits. H05.2, replenishing a bounded receive pool restores
progress and prevents receive-buffer reuse before completion. H05.3, changing depth moves
the bottleneck rather than guaranteeing monotonic speedup.

**Delivery:** `demos/lesson05-send-recv`, `./labctl lesson-05`; prepared credit depths
1/8/64, receiver delay and a no-replenishment bounded negative case. QP setup details are
introduced here, after Lab 04 establishes ownership.

**Evidence / views:** sequence checks, posted/consumed credits, WQE IDs, CQE status,
byte_len, QP transitions, retry/timeouts and both endpoint rates. Credit occupancy timeline,
RTT/throughput vs depth, editable SEND/RECV flow.

**Acceptance / exercises:** no buffer recycled prematurely; expected stall is time bounded;
corrected case completes exactly all messages. Depth 1 vs 16; receiver delay 0 vs 1 ms.
Read post-receive, post-send, CQ drain, refill. Diagnose RNR, CQ errors and credit exhaustion.
No result is measured yet.

**Next limitation:** manually exchanging connection parameters complicates establishment.

### Lab 06 — At which step did connection establishment fail?

**Scenario / baseline:** Lab 05 manually coordinates peer parameters. Measure that baseline
before using RDMA-CM to coordinate address, route and connection establishment.

**Hypotheses:** H06.1, event logs distinguish address, route and connection failures.
H06.2, successful connection setup says nothing about correctly managing data completions.
H06.3, reconnect can converge within a bounded deadline with explicit event ownership.

**Delivery:** `demos/lesson06-rdma-cm`, `./labctl lesson-06`; prepared valid endpoint,
unused server port, unreachable guest address and server-restart cases. Faults are confined
to the guest data path and have deadlines.

**Evidence / views:** CM event type/status, event acknowledgement, monotonic timestamps,
QP state, attempt ID and completed messages. Editable CM state diagram and establishment/
reconnect timeline. Keep setup latency separate from steady-state RTT.

**Acceptance / exercises:** correct event sequence, each event acknowledged once, failures
classified, failed resources released, reconnect eventually succeeds. Change timeout and
retry count; change server restart delay. Read event loop, connect, teardown. Diagnose route,
listener and CM status in that order. No result is measured yet.

**Next limitation:** two-sided messages still require the remote application to participate.

### Lab 07 — What continues when the remote application stops?

**Scenario / baseline:** large block transfer uses SEND/RECV. Prepare equivalent validated
WRITE/READ transfers using the memory registered in Lab 04.

**Hypotheses:** H07.1, valid one-sided access can progress while the remote application is
paused and its registered memory/QP remain live; RXE still uses the remote kernel CPU.
H07.2, invalid rkey/access permissions produce a bounded error rather than a valid transfer.
H07.3, local completion is not proof of application acknowledgement or storage durability.

**Delivery:** `demos/lesson07-one-sided`, `./labctl lesson-07`; transfer sizes 4 KiB/64 KiB/
1 MiB, remote-application pause/resume, revoked access, and explicit application verification.
Use checksums and offsets before discussing throughput.

**Evidence / views:** CQE status, remote checksum after resume, process vs guest CPU,
bytes and rkey generation, phase-labelled syscall summaries and optional RoCE packet capture.
Data-path sequence diagram, throughput vs size, remote application activity timeline.

**Acceptance / exercises:** checksums match; paused-process case is distinguished from
failed-host case; invalid access does not silently commit; no durability claim. Change size;
change pause duration. Read metadata exchange, post-write/read, validation. Diagnose access
flags, address range and CQE errors. No result is measured yet.

**Next limitation:** transfer semantics do not choose an efficient completion strategy.

### Lab 08 — When does polling earn its CPU cost?

**Scenario / baseline:** single-CQE busy polling at both low and high offered load. Then
measure completion notification, batch polling and selective send signaling independently.

**Hypotheses:** H08.1, busy polling trades idle CPU for response latency; its benefit is
load dependent. H08.2, batching reduces poll overhead but can increase waiting time.
H08.3, selective signaling reduces CQ traffic only if ordered completion and outstanding
buffer accounting remain correct. H08.4, a QP error requires reconciliation of all work.

**Delivery:** `demos/lesson08-completions`, `./labctl lesson-08`; busy/event modes, CQ
batch 1/8/32, signaling interval, offered rate and peer termination. Each factor gets its
own A/B pair; notification uses the documented rearm/drain/event-ack protocol.

**Evidence / views:** CPU time per completed byte, empty polls, CQEs, outstanding WRs,
context switches, p99, WC status and flush accounting. CPU/latency scatter, CQ timeline,
editable error/recovery flow.

**Acceptance / exercises:** no missed wakeups in bounded stress runs; no SQ/CQ overflow;
all in-flight work classified on error; no premature reuse. Change offered rate; change CQ
batch. Read poll/event loop, buffer accounting and error reconciliation. Diagnose empty polls,
notification races and flush CQEs. No result is measured yet.

**Next limitation:** microbenchmarks do not include file semantics or commit costs.

## Stage C — Rebuild the experiment around DFS correctness and real workloads

### Lab 09 — How much of a microbenchmark win survives file semantics?

**Scenario / baseline:** a prepared single-node file API uses TCP for control and block
transfer. Introduce RDMA bulk transfer only after the baseline is measured.

**Hypotheses:** H09.1, equal workloads with equal acknowledgement semantics can reveal
whether transport or another stage dominates. H09.2, checksum/commit/control costs reduce
or eliminate a bulk-transport improvement. H09.3, completion alone cannot publish a file.

**Delivery:** `demos/lesson09-minidfs`, `./labctl lesson-09`; prepared TCP/RDMA transport
switch, read/write, file size and concurrency. Keep the first storage backend explicitly
volatile; do not silently compare volatile RDMA with durable TCP.

**Evidence / views:** request IDs, data checksum, acknowledgement meaning, phase timings,
completed files, control/data bytes and CPU. End-to-end throughput/latency and time per phase;
editable control/data/commit sequence derived from earlier observations.

**Acceptance / exercises:** both transports return identical contents and expose the same
success semantics; failed writes are not published. Size 4 KiB vs 4 MiB; concurrency 1 vs 8.
Read API, transport adapter, commit validation. Diagnose the slowest measured phase.
No result is measured yet.

**Next limitation:** one volatile replica cannot tolerate stale writers, retries or failures.

### Lab 10 — Can an old or retried writer corrupt the published state?

**Scenario / baseline:** Lab 09 fails under crashes, retries or replica lag. Add one
mechanism at a time only after its prepared fault case demonstrates the gap.

**Hypotheses:** H10.1, idempotent commit prevents duplicate publication. H10.2, checksums
detect the injected corruption but do not replace atomic publication. H10.3, epoch checks
must protect the data/publication boundary; checking only a control request is insufficient.
H10.4, access revocation needs quiescence/reconciliation of old in-flight work; rotating an
rkey alone is not proof that old writes stopped. H10.5, requiring a replica acknowledgement
changes both success guarantees and latency.

**Delivery:** `demos/lesson10-replication-fencing`, `./labctl lesson-10`; deterministic
fault script with client crash, duplicate commit, corruption, old epoch, delayed write and
replica lag. Run two replica processes on guest A/B with the client on B; label this shared
CPU arrangement and distinguish process faults from independent-host failures.

**Evidence / views:** operation ID, epoch, key generation, checksum, accepted/rejected
commit, in-flight reconciliation, replica acknowledgements and recovered state. Editable
fencing/recovery timeline, failure outcome matrix, latency cost per enabled mechanism.

**Acceptance / exercises:** no stale/duplicate/partial state published; every unresolved
attempt is reconciled or explicitly suspended; exact promised acknowledgement semantics.
Change replica delay; change fault point/seed. Read fault driver, epoch gate, access lifecycle,
commit log and recovery. No result is measured yet; storage durability requires its own
fsync/recovery experiment if introduced.

**Next limitation:** the educational implementation has narrow semantics and topology.

### Lab 11 — What is a fair comparison with an existing file system?

**Scenario / baseline:** reuse the existing NFS/TCP path, with verified transport and a
fixed fio workload. Introduce NFS/RDMA sequentially and verify the actual mount transport.

**Hypotheses:** H11.1, a mount label is insufficient proof of transport selection.
H11.2, tmpfs and virtual-disk runs expose different bottlenecks. H11.3, workload size,
queue depth and concurrency can change the ranking; RXE need not outperform TCP.

**Delivery:** `demos/lesson11-system-comparison`, `./labctl lesson-11`; reuse guest NFS
scripts, add repeated presets for 4 KiB random and 1 MiB sequential access, depth 1/16,
separate tmpfs/disk phases, and normalized fio JSON collection. BeeGFS comparison is an
optional later backend with a separate verified install/compatibility gate; do not make
unverified software support an implicit prerequisite.

**Evidence / views:** `findmnt`, mountstats, fio configuration/JSON, client/server CPU,
bytes/errors and storage backend. Workload facets, latency distribution and CPU per byte.
Compare MiniDFS only on explicitly common semantics; do not rank incompatible APIs.

**Acceptance / exercises:** actual transport verified for each run, identical workload,
cache/direct-I/O/durability semantics declared, repetitions and raw JSON saved. Change block
size; change depth; switch backend. Read mount orchestration then fio collector. Diagnose
shared NFS transport state, cache effects and backend saturation. No result is measured yet.

**Next limitation:** software RoCE cannot measure hardware offload or PCIe effects.

### Lab 12 — Which conclusions survive migration to a physical HCA?

**Scenario / baseline:** carry the same validated suites to two physical Linux nodes with
HCAs. Keep this a separate execution backend; do not change the macOS networking topology.

**Hypotheses:** H12.1, functional invariants survive while performance ranking may change.
H12.2, user/kernel path, remote system CPU, inline threshold, placement and registration
costs differ from RXE. H12.3, hardware benefit depends on workload, NUMA and PCIe placement.

**Delivery:** `demos/lesson12-hardware-revalidation`, `./labctl lesson-12` after an explicit
hardware configuration exists. Begin with a direct two-node link; no purchase or physical
system mutation is part of the current planning release.

**Evidence / views:** HCA/firmware/driver, PCIe link and NUMA locality, link speed, MTU/GID,
CPU placement, process/system CPU, counters, normal-path timing and separate tracing. Plot
RXE and HCA results with their backend labels, never as interchangeable machines.

**Acceptance / exercises:** revalidate correctness/failure behavior before performance;
report exact topology and placement; unsupported metrics remain absent. Change message size;
compare local/remote NUMA placement where the actual machine supports it. Read backend
configuration, capability probe, reused suite. No hardware result is measured yet.

**Remaining boundary:** a direct two-host test does not establish switched congestion,
large-cluster scaling, storage durability or production readiness.

## Next session and delivery gates

1. Run and interpret Lab 01: predict syscall and RTT changes before opening the report.
2. Discuss supported, contradicted and inconclusive hypotheses in the learner's language.
3. Prepare Lab 02 code and collectors; run it on this machine and deliver the English notes
   with actual logs, charts, two parameter exercises and troubleshooting.
4. Continue in order; do not build a later concept around an unverified earlier assumption.

For every subsequent delivery, update the state table and [audit](./lab-audit.md) from actual
source and evidence. A lesson is **planned**, **implemented but unverified**, **experiment
ready**, or **discussed**. Reserve **experiment ready** for a successful default run,
correctness checks, evidence report, and cleanup. Learner understanding cannot be inferred
from an automated test.

## Technical references used to constrain the hypotheses

- [Linux TCP manual](https://man7.org/linux/man-pages/man7/tcp.7.html): stream semantics
  and TCP_NODELAY; the precise timing effect remains an experiment.
- [Linux userspace verbs](https://docs.kernel.org/infiniband/user_verbs.html): resource
  management and typical hardware fast path; this does not establish RXE offload.
- [RXE manual](https://man7.org/linux/man-pages/man7/rxe.7.html): software RDMA provider.
- [Completion queue polling](https://www.man7.org/linux/man-pages/man3/ibv_poll_cq.3.html):
  CQE fields, failure status and CQ overrun; local completion is not a storage contract.
