# Lesson 01: Test the Cost of a Small Remote Access

## 1. Scenario and problem

A DFS client needs a small metadata item from a storage node. Requests must be reliable,
and each response must match its request. What does the simplest remote access cost on
this machine? Do not assume that TCP is slow or that another transport must be faster.

No coding is required. All variants are prepared; your work is to predict, run, compare,
and explain. Optional code reading comes after observing the experiment.

## 2. Existing approach

Use one persistent TCP connection, a four-byte big-endian length prefix, and an echo server.
The baseline writes the header and payload separately, then reads the response header and
payload. Only one request is outstanding at a time. Both endpoints enable TCP_NODELAY by
default. The server verifies framing; the client verifies echoed contents.

This frame is a minimal prerequisite for a runnable demo. Lab 02 investigates why framing
is necessary using forced split/coalesced input and a prepared incorrect parser.

## 3. Falsifiable questions: predict before opening the report

Record a direction and a possible counterexample for each hypothesis:

| ID | Hypothesis | Observation that could contradict it |
|---|---|---|
| H01.1 | A logical round trip crosses the client socket syscall boundary multiple times | Socket calls divided by completed requests are near one |
| H01.2a | Joining header and payload reduces send calls | The joined variant still makes the same number of send calls |
| H01.2b | Fewer sends improve RTT and throughput for this workload | Repeated latency/throughput overlaps or regresses |
| H01.3 | 4 KiB RTT is not 64 times the 64 B RTT | Observed ratio is near 64 |
| H01.4 | Turning off client NODELAY affects the split-write case | Repeated measurements show no detectable change |

Predict approximate p50/p99 RTT, the send/receive count per request, and the size effect.
H01.4 is a parameter exercise; it is not measured in the default suite.

## 4. Minimal prepared experiment

Run from the repository root:

```bash
./labctl lesson-01
```

The runner copies and builds the Rust demo on both guests, then executes three cases three
times each:

| Case | Payload | Writes | Purpose |
|---|---|---|---|
| split | 64 B by default | Header and payload separately | Familiar baseline |
| coalesced | Same as split | Reusable header+payload buffer | Change only the write strategy on both endpoints |
| large | 4 KiB | Separate header/payload | Change only payload relative to the default baseline |

The default is 200 warmup requests, 10,000 measured requests, and a separate 1,000-request
strace run with no warmup for each case/repetition. Baseline/coalesced order alternates.
Coalescing uses a reusable buffer but includes the extra payload copy in the measured cost.
It changes both client and server sends; it cannot isolate their individual latency effects.

A changed baseline payload changes both split/coalesced cases. The large case remains
4 KiB, so choosing 4 KiB as the baseline intentionally removes the size contrast.

Raw files use `results/<timestamp>/lesson01-<case>-r<repeat>-*`. The runner checks return
codes, response equality and server frame totals, generates a report, and automatically
shuts the guests down even when an experiment fails. Shutdown failures are reported.

Optional reading order in [`main.rs`](../demos/lesson01-tcp-baseline/src/main.rs):
`write_frame`, `read_frame`, `round_trip`, `run_client`, `handle_connection`, `parse_args`.
For experiment orchestration read `run_lesson01_case` and `cmd_lesson_01` in `labctl`, then
`scripts/lesson01-report.py`. No source change is required for the exercises.

## 5. Actual observation and output fields

After the command finishes, open the printed `lesson01-report.html`. It contains:

- p50 and p99 RTT charts, throughput and socket calls/op, each with per-run range;
- an empirical CDF from individual untraced RTT samples;
- a table of each run with links to timing, trace, server and sample evidence;
- source hashes, guest kernel/toolchain, VM resources and route/device state.

Observe `rounds`, `warmup`, `payload_bytes`, `write_mode`, `nodelay`,
`throughput_ops_per_sec`, `latency_us`, and `server_total_frames`.
Each server should handle 11,200 frames with the default settings: 10,200 from the normal
run including warmup, plus 1,000 from tracing. A performance number is invalid if those
counts or response checks fail.

The normal run is the performance result. The strace run is diagnostic evidence only:
tracing perturbs scheduling and syscall execution. Counts/op use sendto, recvfrom, sendmsg
and recvmsg, excluding initialization and stdout. They describe only client socket calls,
not server calls, CPU time or packet count.

### Measured on this machine: 2026-10-14, Asia/Singapore

Evidence: [`20261014-002354-51176`](../results/20261014-002354-51176/lesson01-report.html).
QEMU 11.0.3, four vCPUs and 6 GiB per guest, guest Rust 1.75.0, Linux 6.8.0-136-generic,
virtio over a localhost socket. Both RXE links were ACTIVE, but this lesson measures TCP.
The following are medians across three independent runs, not pooled percentiles:

| Case | p50 RTT (µs) | p99 RTT (µs) | Throughput (ops/s) | Client socket calls/op |
|---|---:|---:|---:|---:|
| split / 64 B | 723.834 | 876.125 | 1390.15 | 4.000 |
| coalesced / 64 B | 531.791 | 657.416 | 1864.97 | 3.000 |
| split / 4 KiB | 727.083 | 984.000 | 1382.07 | 4.000 |

Split throughput ranged from 1384.60 to 1392.38 ops/s; coalesced from 1844.09 to
1869.55 ops/s. Coalesced p99 ranged from 650.083 to 816.750 µs. Keep that spread visible.
All nine server totals were 11,200 and all 90,000 measured echo samples passed validation.
Both guests shut down normally after the suite; the status command reported stopped.

Historical comparison: the retained `results/20260730-000244/` baseline has p50 500.833 µs,
p99 721.500 µs and 2047.35 ops/s, with 4 socket calls/op. It is a different run/environment
snapshot, not a matched control for the new code. Use same-suite A/B for gain claims.

## 6. Evidence-based explanation

H01.1 is supported here: the traced split case has 2,000 sends and 2,000 receives for
1,000 requests. The two writes and two reads explain four client socket calls per request
in this run. `write_all` and `read_exact` can require additional calls under short I/O;
four is an observation, not a guarantee.

H01.2a is supported: coalescing produces 1,000 sends and 2,000 receives. Only the write
side was joined; receive header/payload still use separate reads. H01.2b is supported for
this suite: median throughput increased by 34.2% and median p50 fell by 26.5%. These paired
observations support a local benefit, but they do not establish the share caused by syscall
cost versus packetization, scheduling or remote processing. Packet/CPU collectors have not
been added, so those causal claims remain unmeasured.

H01.3 is supported here: 4 KiB median p50 is about 1.004 times the 64 B baseline, not
64 times. The payload is 64 times larger, yet this strict ping-pong path is dominated by
other costs at these sizes. The larger p99 cautions against treating the cost as identical.
H01.4 remains untested until you run the NODELAY exercise.

The diagrams in a later lab explain protocol flow; the charts here visualize measured
performance. None of these observations establish physical NIC or HCA behavior.

## 7. Local improvement and parameter exercises

The evidence justifies a local improvement: combine header and payload into one send
buffer for this small-message workload. It saves one observed client send call at the cost
of an extra user-space copy. More complex zero-copy strategies are not introduced yet.

Exercise A: change payload, holding all other settings constant.

```bash
RDMA_LAB_LESSON01_PAYLOAD=256 ./labctl lesson-01
```

Predict whether copying a larger frame reduces the coalescing advantage. Compare against
the split case in the same new suite.

Exercise B: assess run-to-run variation rather than changing the code.

```bash
RDMA_LAB_LESSON01_REPEATS=5 ./labctl lesson-01
```

Predict whether the ranges remain separated. More repetitions do not guarantee stable
p99; inspect individual runs and avoid discarding slow samples without evidence.

Exercise C: turn off client NODELAY, starting with a bounded small run.

```bash
RDMA_LAB_LESSON01_NODELAY=false \
RDMA_LAB_LESSON01_ROUNDS=200 \
RDMA_LAB_LESSON01_TRACE_ROUNDS=100 ./labctl lesson-01
```

The server still uses NODELAY=true. This tests an asymmetric setting, not disabling
NODELAY on both peers. Nagle/delayed ACK interaction is a hypothesis, not proof of a fixed
40 ms delay. Use the [TCP manual](https://man7.org/linux/man-pages/man7/tcp.7.html) for
option semantics; packet capture would be needed to attribute the exact timing mechanism.

## 8. New limitation and troubleshooting

The client still waits for each response before sending the next request. It cannot
amortize several requests into one batch, exploit multiple in-flight requests, or show
how a slow peer creates memory pressure. Those are Lab 02 questions.

If the command fails:

- Missing disks: initialize with `./labctl up`; missing guest cargo/strace: provision.
- Missing host Python: the report builder requires Python 3, using only its standard library.
- SSH failure: inspect `.lab/nodes/<node>/serial.log`, `./labctl status`, and loopback port
  ownership. Do not change host routing or disable VPN/TUN to fix guest access.
- Timeout: inspect the case's server/client/strace logs; try a smaller sample count for
  NODELAY=false. The server has a 120-second case deadline; long exercises may exceed it.
- Report failure: incomplete runs or incorrect frame/sample totals are rejected. Preserve
  the raw logs; repair/re-run the suite rather than filling in missing values.
- Rebuild a report without starting VMs: `./labctl report results/<timestamp>`.
- Check cleanup: `./labctl status`; if necessary, run `./labctl stop` and investigate.

## 9. Lesson solution and applicability boundary

Persistent framed TCP provides a correct minimal metadata exchange. Under the tested
QEMU workload, joining writes reduces observed syscall count and improves RTT/throughput.
It does not remove kernel TCP processing, receive calls, request serialization, or the
remote application work. A prepared batched, bounded protocol is the next experiment.
