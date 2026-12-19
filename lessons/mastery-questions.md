# Moonlight Mastery Question Bank

## Purpose and Verification Contract

In this lab, writing boilerplate code is not the goal. The learning outcome is **verifiable
systems comprehension**: being able to reason from first principles, interpret real evidence
without overclaiming, identify failure and concurrency boundaries, and transfer the mechanism
to AI infrastructure systems (such as vLLM `KVConnector` / PD disaggregation, distributed KV
stores like Mooncake/LMCache, 3FS-style RDMA storage, and distributed training async
checkpointing).

A lab is considered **mastered** when the learner can articulate a clear, self-consistent
line of reasoning for every question in that lab during a Socratic discussion with the
assistant—without needing to memorize API names or code lines.

## Four-Dimension Question Rubric

Every lab's mastery questions cover four dimensions (4–5 questions per lab, designed to fit
inside one 90-minute focus session):

1. **Mechanism & Trade-off**: Why is the protocol or data path designed this way, and what
   breaks or regresses if you choose a simpler alternative?
2. **Evidence Attribution & Fidelity Boundary**: Given actual measurements from this lab,
   what causal claim is supported, what remains unmeasured, and what cannot be extrapolated
   from QEMU/RXE to physical HCAs?
3. **Failure & Concurrency Invariant**: Where does progress stall, memory leak, or state
   corrupt under slow peers, retries, aborts, or stale writers?
4. **AI Infra Transfer**: How does this exact low-level mechanism show up in distributed
   inference (vLLM / PD disaggregation / KV Cache) or distributed training (3FS / Async
   Checkpoint)?

---

## Stage A — Establish Costs and Exhaust Simple TCP Improvements

### Lab 01 — TCP Small-Message Baseline *(Experiment Ready; Evidence-Grounded)*

> Grounded in measured evidence from [`20261014-002354-51176`](../results/20261014-002354-51176/lesson01-report.html):
> split/64 B (median p50 `723.834 µs`, `1390.15 ops/s`, `4.0` client socket calls/op),
> coalesced/64 B (median p50 `531.791 µs`, `1864.97 ops/s`, `3.0` client socket calls/op),
> split/4 KiB (median p50 `727.083 µs`, `1382.07 ops/s`, `4.0` client socket calls/op).

#### Q1.1 (Mechanism & Trade-off) — Why did adding a user-space copy make the request faster?
Coalescing copies the header and payload into an extra user-space buffer before sending, yet
median p50 RTT dropped by ~26.5% (`723.8 µs` → `531.8 µs`) and throughput rose by ~34.2%.
- **What a clear answer must hit**: For tiny messages (64 B), a user-space `memcpy` in L1/L2
  cache costs nanoseconds, whereas crossing the syscall boundary + kernel TCP send path +
  potential extra packetization/scheduling costs tens to hundreds of microseconds. You traded
  a tiny fixed copy cost to eliminate a much larger per-send boundary cost.
- **Socratic follow-up**: At what payload size or workload pattern would that extra user-space
  copy stop being a net win (leading to scatter-gather `writev` or zero-copy)?

#### Q1.2 (Evidence Attribution) — What does the measured data *not* prove?
In the Lab 01 report, coalescing reduced client socket calls from 4 to 3 and cut p50 RTT by
~192 µs. Why is it **wrong** to conclude "one Linux syscall costs ~192 µs on this machine" or
"TCP is slow compared to RDMA"?
- **What a clear answer must hit**:
  1. Both client and server switched to coalesced writes simultaneously, so you cannot isolate
     client vs. server contribution.
  2. Fewer `write` calls also change TCP packetization, virtio/QEMU virtual NIC scheduling,
     and peer wakeup behavior—`strace` only counts client syscalls, not packets or CPU time.
  3. `strace` was run separately because tracing itself perturbs timing.
  4. QEMU virtio over localhost socket is a virtualized educational environment, not physical
     NIC or HCA performance.
- **Socratic follow-up**: If you wanted to prove whether the 192 µs came from syscall overhead
  vs. extra TCP packets/wakeups, what exact diagnostic evidence would you collect next?

#### Q1.3 (Mechanism & Scaling) — Why did 64× more payload barely change p50 RTT?
Increasing payload from 64 B to 4 KiB (64×) changed median p50 RTT from `723.8 µs` to
`727.1 µs` (~1.004×), while p99 moved from `876.1 µs` to `984.0 µs`.
- **What a clear answer must hit**: In strict 1-in-flight ping-pong at small sizes, latency is
  dominated by fixed per-round-trip overhead (syscalls, kernel stack, scheduling, virtualization
  hop), not serialization bandwidth (`payload / bandwidth`). Bandwidth only starts dominating
  once transmission/copy time approaches the fixed RTT floor. Meanwhile, p99 is more sensitive
  to queueing/scheduling jitter and segmentation/buffer effects.
- **Socratic follow-up**: Why does this single result immediately explain why "sending one
  tiny metadata RPC at a time" starves a high-bandwidth link regardless of whether the wire is
  10 GbE or 400 GbE?

#### Q1.4 (Failure & Parameter Boundary) — Why is `TCP_NODELAY=false` asymmetric in Exercise C?
Exercise C disables `TCP_NODELAY` only on the client while the server keeps `TCP_NODELAY=true`.
What interaction can occur with split writes, and why shouldn't you blindly quote "40 ms delay"?
- **What a clear answer must hit**: With split writes (`write(header)` then `write(payload)`),
  Nagle's algorithm on the client may hold the second small segment waiting for an ACK of the
  first, interacting with the peer's delayed ACK timer. However, the exact delay depends on
  kernel settings, peer reply timing, and whether both sides disable `TCP_NODELAY`—without
  packet capture, asserting a fixed 40 ms mechanism is an untested assumption.
- **Socratic follow-up**: Why does coalescing header+payload into one send make `TCP_NODELAY`
  far less likely to trigger Nagle stalls on a single-request ping-pong workload?

#### Q1.5 (AI Infra Transfer) — How does Lab 01's bottleneck map to vLLM and distributed storage?
- **What a clear answer must hit**: Any control plane or RPC layer that performs fine-grained,
  synchronous ping-pong exchanges (e.g., per-block KV Cache metadata lookups, small RPCs to a
  metadata server in a DFS, or synchronous CPU-to-worker scheduling steps) hits a fixed
  per-operation latency floor long before saturating link bandwidth. That motivates Lab 02
  (pipelining/batching/backpressure) before reaching for RDMA.

---

### Lab 02 — Stream Framing, Batching, and Bounded Backpressure *(Planned — refine with measured data after implementation)*

1. **Stream Boundary Invariant**: Why does a TCP `read()` never guarantee message boundaries,
   and what exact failure modes appear under forced splitting/coalescing without length framing?
2. **Throughput vs. Tail-Latency Trade-off**: When batching 1 → 4 → 16 → 64 requests amortizes
   send overhead, why does the *first* request in a batch pay extra waiting latency, and how
   does this mirror vLLM's TTFT vs. TPOT / `max_num_batched_tokens` trade-off?
3. **Unbounded Queue Collapse**: Under a slow server, why does an unbounded producer queue
   turn a temporary slowdown into OOM or catastrophic tail latency, and how does a bounded queue
   propagate backpressure upstream?
4. **Remaining TCP Ceiling**: Even after framing, batching, and backpressure are fixed, what
   work still happens on both endpoints' CPUs and kernels that TCP cannot eliminate?

---

## Stage B — Establish RDMA Behavior Before Claiming Optimization

### Lab 03 — RDMA Device, Port, GID, and Path Discovery *(Planned)*

1. **Existence ≠ Readiness**: Why can an RDMA device appear in `ibv_devinfo` while an
   application still fails to connect? Trace the exact chain: `netdev` → route → port state →
   GID index → peer reachability.
2. **RoCEv2 GID Selection**: Why does selecting the wrong GID index break cross-node RDMA even
   when regular IP `ping` works?
3. **RXE Fidelity Boundary**: What verbs behaviors *can* Soft-RoCE (RXE) teach faithfully
   (state machines, credits, memory keys, error semantics), and what hardware effects *cannot*
   be observed on RXE (DMA offload, PCIe/NUMA locality, zero-CPU kernel bypass)?

### Lab 04 — Verbs Ownership, Registration Cost, and Resource Reuse *(Planned)*

1. **Why Memory Registration (`MR`) Is Expensive**: What is the kernel/NIC actually doing
   during `ibv_reg_mr` (page pinning, virtual-to-physical translation tables, `lkey`/`rkey`),
   and why must production systems (vLLM `KVConnector` / NIXL / Mooncake) pre-register slab
   pools at startup instead of per-request?
2. **Resource Ownership DAG**: Why must verbs objects (`Context`, `PD`, `MR`, `CQ`, `QP`) be
   destroyed in a strict dependency order, and what happens if a buffer is freed or reused while
   a registered operation is still in flight?
3. **AI Infra Transfer (Leak & Abort)**: In distributed KV Cache offloading or PD
   disaggregation, why do request cancellations (`Abort`) easily cause pinned memory leaks or
   use-after-free bugs if buffer ownership isn't tied to CQE completion?

### Lab 05 — RC SEND/RECV and Receive-Credit Management *(Planned)*

1. **Why Reliable Connected (RC) Still Stalls**: RC guarantees reliable, in-order delivery—so
   why can a sender stall with RNR (Receiver Not Ready) retries or fail outright if the receiver
   has no pre-posted `RECV` WRs?
2. **Credit Accounting & Buffer Recycling**: How does explicit receive-credit replenishment
   prevent both RNR stalls and premature overwrite of receive buffers?
3. **Queue Depth Is Not Free**: Why does increasing posted depth from 1 → 8 → 64 move the
   bottleneck rather than guaranteeing monotonic speedup (memory footprint, cache locality,
   queueing delay)?

### Lab 06 — RDMA-CM Connection Events and Failure Boundaries *(Planned)*

1. **Failure Localization**: Given an RDMA-CM event log (`ADDR_RESOLVED`, `ROUTE_RESOLVED`,
   `ESTABLISHED`, `REJECTED`, `DISCONNECTED`), how do you pinpoint whether a failure is DNS/IP
   resolution, routing/GID, missing listener, or mid-transfer peer crash?
2. **Event Ownership & Reconnect Convergence**: Why must every CM event be acknowledged
   exactly once, and why does "CM `ESTABLISHED`" say nothing about whether data-plane
   completions are safely drained?
3. **AI Infra Transfer**: How does this map to PD-disaggregated Prefill↔Decode node reconnects
   and worker restart handling in a serving cluster?

### Lab 07 — One-Sided RDMA WRITE/READ and Completion Semantics *(Planned)*

1. **Remote Application Bypass vs. Host Alive**: Why can a valid `RDMA WRITE/READ` continue
   making progress while the remote *application process* is paused (`SIGSTOP`), why does RXE
   still burn remote *kernel* CPU here, and why is "paused process" fundamentally different
   from "dead host"?
2. **Completion Is Not Durability or Visibility**: When the initiator sees a successful local
   CQE for `RDMA WRITE`, what does that actually guarantee—and why is it **neither** proof that
   the remote application saw the data **nor** proof that data is durable on storage?
3. **Access Control Boundary**: What happens when an `rkey` is invalid, revoked, or out of
   bounds, and why does one-sided access still require a control plane to coordinate memory
   leases and offsets?
4. **AI Infra Transfer (PD Disaggregation & Mooncake)**: Why do NIXL / Mooncake Store prefer
   one-sided `RDMA WRITE/READ` for bulk KV Cache blocks instead of two-sided `SEND/RECV`, and
   how do they solve the "remote side doesn't know when a `WRITE` finished" problem?

### Lab 08 — CQ Polling, Notification, Batching, and Error Recovery *(Planned)*

1. **Busy Polling vs. Event Notification**: At low load vs. high load, when does busy polling
   earn its 100% CPU-core burn, and what is the exact race condition that the
   `rearm → drain → wait → ack` notification protocol exists to prevent?
2. **Selective Signaling Invariant**: How does selective send signaling cut CQ traffic, and
   what breaks (SQ overflow / premature buffer reuse) if you miscalculate the signaling
   interval?
3. **QP Error State Reconciliation**: Once a QP transitions to `ERROR`, why do all remaining
   posted WRs flush with error CQEs, and why must the application reconcile every in-flight
   buffer before tearing down or retrying?
4. **AI Infra Transfer (Training & Inference Overlap)**: How does CQ polling/batching trade
   CPU overhead against tail latency in async KV transfers or distributed training
   communication/compute overlap?

---

## Stage C — Rebuild Around DFS Correctness and Real Workloads

### Lab 09 — Single-Replica MiniDFS End-to-End Data Path *(Planned)*

1. **Amdahl's Law on the Full File Path**: When you wrap RDMA bulk transfer inside a real file
   API (control RPC + data transfer + checksum + commit), why can a huge microbenchmark
   transport win shrink or vanish end-to-end?
2. **Fair Comparison Discipline**: Why is comparing volatile RDMA against durable (`fsync`)
   TCP invalid, and what invariants must match before claiming one transport beats another?
3. **Atomic Publication**: Why can an `RDMA WRITE` CQE never by itself publish a file, and
   what exact separation between "data plane write" and "control plane commit" prevents readers
   from seeing torn data?

### Lab 10 — Epochs, Checksums, Replication, and Fencing *(Planned)*

1. **Stale Writer / Delayed RDMA Write Hazard**: Suppose Client A gets stalled, loses its
   lease, and Client B takes over—why is checking the epoch only on the *control-plane commit*
   insufficient if Client A still holds a valid `rkey` for one-sided `RDMA WRITE`?
2. **Why Rotating `rkey` Alone Is Not Enough**: Why does revoking/rotating an `rkey` still
   require quiescence/reconciliation of in-flight writes before reusing or publishing the
   target region?
3. **Idempotency vs. Corruption vs. Replication Cost**: Distinguish what each mechanism
   actually protects against (idempotent commit = duplicate retry; checksum = bit/payload
   corruption; replica ack = node fault tolerance) and the latency tax each one adds.
4. **AI Infra Transfer (3FS & Async Checkpoint)**: How do these exact invariants (epochs,
   fencing, checksums, replication acks) protect a 3FS-style distributed storage engine and a
   distributed training **Async Checkpoint** pipeline from silent corruption under stragglers
   and worker crashes?

---

## Optional Extensions (Q4+ / Hardware-Dependent)

- **Lab 11 (System Comparison — NFS/TCP vs. NFS/RDMA)**: How do you verify the *actual* mount
  transport (not just mount flags), separate `tmpfs` vs. disk bottlenecks, and avoid comparing
  incompatible cache/durability semantics?
- **Lab 12 (Physical HCA Revalidation)**: Which functional invariants from RXE must hold
  unchanged on real ConnectX HCAs, and which performance conclusions (remote CPU, inline
  threshold, registration cost, PCIe/NUMA locality) must be re-measured from scratch?
