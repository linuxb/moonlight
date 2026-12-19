# RDMA / Kernel-Bypass DFS Learning Lab on a macOS M2 Max

This is a dual-node Linux learning lab with retained historical validation for libibverbs, RDMA-CM,
Soft-RoCE, NFS/RDMA, and the data-plane design of an educational distributed file system.

The most important boundaries are:

- macOS itself does not run the Linux verbs/RDMA stack.
- The lab uses RXE (Soft-RoCE) inside two Ubuntu 24.04 ARM64 VMs.
- RXE can validate APIs, protocols, state machines, and failure handling, but it cannot
  reproduce HCA DMA, doorbells, PCIe MMIO, CPU offload, hardware latency, or true
  steady-state kernel bypass.

## VPN-Safe Architecture

Multipass `vmnet-shared` networking conflicts with the current Clash Verge gVisor TUN.
macOS resolves the VM ARP entries and displays the correct host route, but sending traffic
to a VM still returns `No route to host`. Explicit source binding and Mihomo runtime
`route-exclude-address` settings did not solve the problem in this environment.

The lab therefore no longer depends on Multipass networking and does not require disabling
TUN:

```text
                          macOS M2 Max
              Clash/VPN remains enabled and unchanged

     Management                               Management
  127.0.0.1:2222                           127.0.0.1:2223
         | QEMU slirp                           | QEMU slirp
         v                                      v
+------------------+   localhost TCP   +------------------+
| rdma-a           |<=================>| rdma-b           |
| Ubuntu 24.04     |   QEMU Ethernet   | Ubuntu 24.04     |
| rdma0 10.77.0.1  |   socket :19000   | rdma0 10.77.0.2  |
| rdma_rxe -> rxe0 |                    | rdma_rxe -> rxe0 |
+------------------+                    +------------------+
```

The host exposes only three loopback listeners while the VMs are running:

- `127.0.0.1:2222`: SSH for `rdma-a`
- `127.0.0.1:2223`: SSH for `rdma-b`
- `127.0.0.1:19000`: Ethernet socket between the two QEMU VMs

The design creates no macOS virtual bridge, physical-interface bridge, additional system
route, or Network Extension. VM access to Ubuntu repositories goes through QEMU slirp and
reuses the host's normal VPN path. RDMA packets between the VMs remain inside a localhost
socket connecting the two QEMU processes.

The previously created Multipass instances named `rdma-a` and `rdma-b` are stopped and
retained. This lab no longer uses them.

## Host Requirements

- An Apple Silicon Mac with at least 16 GiB of allocatable memory and 60 GiB of free disk
  space recommended
- Homebrew
- Homebrew QEMU with the `user/libslirp` and `socket` network backends

Install QEMU:

```bash
brew install qemu
```

Homebrew QEMU 11.0.3 is installed and validated on the current machine. Each VM uses the
following defaults:

- 4 vCPUs
- 6 GiB of memory
- a 25 GiB copy-on-write virtual disk
- Ubuntu 24.04 ARM64

Common resource overrides:

```bash
export RDMA_LAB_CPUS=4
export RDMA_LAB_MEMORY=6G
export RDMA_LAB_DISK=25G
export RDMA_LAB_SSH_PORT_A=2222
export RDMA_LAB_SSH_PORT_B=2223
export RDMA_LAB_DATA_PORT=19000
```

Runtime state is stored under `.lab/`. The Ubuntu base image is downloaded only once, and
both VMs use qcow2 overlays rather than full 25 GiB image copies.

## Quick Start

Create, start, and provision both VMs for the first time:

```bash
./labctl up
```

Provisioning installs the running kernel's `linux-modules-extra`, `rdma-core`, perftest,
NFS/RDMA, development headers, Rust, Cargo, fio, iperf3, and related tools. RXE is bound
explicitly to `rdma0`. Guest package installation uses the USTC Ubuntu-ports mirror by
default. To retain the official Ubuntu mirror:

```bash
RDMA_LAB_USE_USTC_MIRROR=0 ./labctl provision
```

Verify point-to-point IP connectivity, `rxe0`, verbs, and RDMA-CM:

```bash
./labctl verify
```

Run TCP, RDMA WRITE bandwidth, and RDMA WRITE latency microbenchmarks:

```bash
./labctl bench
```

Configure and sequentially verify NFS/RDMA and NFS/TCP:

```bash
./labctl nfs-up
```

Run a sequential fio comparison against the same tmpfs export:

```bash
./labctl nfs-bench
```

NFSv4 reuses the first transport established for the same server identity. To avoid two
mountpoints appearing to use different transports while both actually reuse the first one,
the scripts unmount, remount, and test each transport sequentially.

Inspect status or enter a node:

```bash
./labctl status
./labctl shell-a
./labctl shell-b
```

Stop the VMs without deleting their disks:

```bash
./labctl stop
```

Any command that needs the VMs will restart them in the correct order. Deleting both overlay
disks requires explicit confirmation. The base image, SSH key, and benchmark results are
retained:

```bash
RDMA_LAB_CONFIRM_DESTROY=yes ./labctl destroy
```

## Formal Course

Repository language, programming-language priority, and teaching rules are recorded in
[`AGENTS.md`](./AGENTS.md). The curriculum is hypothesis-driven: run prepared baseline code, predict observable
results, compare controlled variants using performance and low-level evidence, and only
then summarize the lesson solution. The learner does not need to write code.

Core control flows, data paths, resource lifecycles, and failure sequences may also include
an editable Draw.io or Excalidraw source under [`diagrams/`](./diagrams/). Diagrams support
the explanation but do not replace runnable code or measured evidence.

See [`lessons/README.md`](./lessons/README.md) for your visible roadmap,
[`the full plan`](./lessons/learning-roadmap.md) for all twelve experiment designs, and
[`the audit`](./lessons/lab-audit.md) for verified implementation status. Progress one
lab at a time. Start with the Rust TCP
baseline:

```bash
./labctl lesson-01
```

Lesson 01 compiles prepared split/coalesced variants, repeats the comparison, records
RTT samples and separate `strace -c` evidence, produces an offline visual report, and
shuts down both VMs. Read [`lessons/01-tcp-baseline.md`](./lessons/01-tcp-baseline.md);
code reading is optional. Labs 02–12 are planned, not yet implemented.

### VS Code and rust-analyzer

Open the repository root, not only an individual source file:

```text
/Users/linzhenbin/workspace/my_proj/training/moonlight
```

The root [`Cargo.toml`](./Cargo.toml) defines a Cargo workspace containing every Rust lesson
crate. [`rust-toolchain.toml`](./rust-toolchain.toml) pins the host editor and workspace to
Rust 1.97.0 with matching `rust-analyzer`, `rust-src`, `rustfmt`, and `clippy` components.
The following commands must report Rust 1.97.0 and succeed from the repository root:

```bash
rustc --version
rust-analyzer --version
cargo metadata --format-version 1 --no-deps
```

If VS Code still shows a stale `failed to find any projects` message after pulling or
creating the root workspace manifest, run **Rust Analyzer: Restart server** from the command
palette. If necessary, follow it with **Developer: Reload Window**.

## Historical Validated Results

The following checks completed successfully on this machine on 2026-07-29:

- `rdma0` addresses: `10.77.0.1/30` and `10.77.0.2/30`
- bidirectional ping: 0% packet loss
- `rxe0` on both nodes: `ACTIVE / LINK_UP`
- RDMA-CM `rping`: ten successful data exchanges
- TCP iperf3: approximately 2.33 Gbit/s
- Soft-RoCE RDMA WRITE: approximately 0.99 Gbit/s
- 2-byte RDMA WRITE: approximately 217 microseconds average and 332 microseconds p99
- NFSv4.2/RDMA mount: `proto=rdma,port=20049`
- NFSv4.2/TCP mount: `proto=tcp`

Historical result directories (some are absent from this workspace):

- `results/20260729-225927/`: RDMA-CM verification
- `results/20260729-225940/`: TCP and RDMA microbenchmarks
- `results/20260729-230257/`: NFS/TCP and NFS/RDMA fio comparison
- `results/20260729-233928/`: Lesson 01 TCP and syscall baseline
- `results/20260730-000244/`: Lesson 01 full runtime regression after workspace setup

These measurements are functional and relative baselines for QEMU, virtio, RXE, and a
localhost socket. Do not compare them directly with physical ConnectX HCA results. TCP being
faster than Soft-RoCE in the 512 MiB NFS sequential-write run is reasonable: software RoCE
adds protocol processing without hardware offload.

## What This Lab Can and Cannot Validate

The lab can teach and validate:

- Protection Domains, Memory Regions, Completion Queues, and Queue Pairs
- SEND/RECV, RDMA READ, RDMA WRITE, and atomic operations
- RDMA-CM address resolution, route resolution, and connection establishment
- NFS/RDMA deployment and transport paths
- timeouts, reconnection, backpressure, queue depth, and failure handling
- data-plane design differences between two-sided and one-sided operations

The lab cannot validate:

- HCA doorbells, PCIe MMIO, hardware DMA, or real zero-copy behavior
- RoCE PFC, ECN, DCQCN, switch congestion, or loss behavior
- hardware-scale microsecond latency, line-rate throughput, NUMA/PCIe topology, or GPUDirect
- CPU-offload benefits on physical hardware

## Recommended Technical Progression

### Stage 1: Transport and APIs

1. Use `ibv_devinfo`, `rdma link`, and `rdma resource` to inspect devices, ports, and
   objects.
2. Use `rping` to understand RDMA-CM.
3. Use `ibv_rc_pingpong` to study RC QP state transitions.
4. Use `ib_send_*`, `ib_write_*`, `ib_read_*`, and `ib_atomic_*` to compare two-sided and
   one-sided operations.
5. Use `strace -c` and `perf stat` to compare initialization and steady-state paths.
6. Use `tcpdump -ni rdma0 udp port 4791` to observe RoCEv2 packets.

### Stage 2: Storage Path

1. Compare NFS/TCP with NFS/RDMA.
2. Compare a server-side tmpfs with a virtual disk to separate network and storage
   bottlenecks.
3. Test 4 KiB random I/O, 1 MiB sequential I/O, different queue depths, and concurrency
   levels.
4. Record throughput, p50/p99 latency, CPU usage, context switches, retransmissions, and
   errors.

### Stage 3: Educational MiniDFS

Build only an explainable data plane at first:

- use TCP or gRPC for metadata and leases;
- use an RC QP for bulk data;
- let the client obtain a remote address, rkey, extent, and epoch from the control plane;
- write with RDMA WRITE, then commit metadata with SEND or WRITE-with-immediate;
- read with RDMA READ;
- begin with one replica, then add primary-backup replication, checksums, timeouts, and
  fencing;
- begin with a POSIX-style CLI and add FUSE only after the data path is understood.

Required failure tests include stale rkeys, server restarts, partial writes, duplicate
commits, QP errors, client timeouts, epoch changes, and lagging replicas.

### Stage 4: Existing Parallel File Systems

1. **BeeGFS**: its architecture is approachable, and both client and server support an
   ibverbs-based RDMA path.
2. **NFS/RDMA or CephFS plus NFS/RDMA**: these can reuse the current lab more easily.
3. **Lustre with LNet o2ib**: defer it until later because its kernel, networking, and
   operational requirements are more complex.
4. **SPDK NVMe-oF/RDMA**: it is not a DFS, but it is useful for studying userspace polling,
   zero-copy concepts, and NVMe/RDMA.

The support and maturity of the Ceph asynchronous RDMA messenger make it a poor first
RDMA-DFS learning path.

## Upgrade Path to Physical RDMA

The least expensive physical lab with the fewest network variables uses two directly
connected Linux hosts:

```text
Mac control host
  |-- SSH --> Linux A -- ConnectX-4/5 -- DAC/AOC -- ConnectX-4/5 -- Linux B
  `-- Git, metrics, and dashboards
```

Recommended hardware:

- two x86_64 Linux hosts with PCIe Gen3 x8 or better slots;
- one used ConnectX-4, ConnectX-4 Lx, or ConnectX-5 per host;
- 25/50/100 GbE models for RoCE, or VPI/IB models for InfiniBand;
- a direct DAC/AOC link for the first two-node setup, without a switch;
- at least 32 GiB of RAM and one NVMe SSD per host.

Do not buy a Thunderbolt PCIe enclosure to attach an HCA to the Mac for this purpose. macOS
lacks the corresponding RDMA driver stack, and common Mac virtualization products do not
provide this PCIe passthrough path. InfiniBand requires a Subnet Manager. A direct two-node
RoCE link does not require PFC; add a PFC/ECN-capable switch only when studying switched
network congestion.

## References

- [Apple: Virtualize Linux on a Mac](https://developer.apple.com/documentation/virtualization/virtualize-linux-on-a-mac)
- [QEMU network device emulation](https://www.qemu.org/docs/master/system/devices/net.html)
- [Mihomo TUN `route-exclude-address`](https://wiki.metacubex.one/en/config/inbound/tun/)
- [rdma-core: RXE and Soft-iWARP configuration](https://github.com/linux-rdma/rdma-core)
- [Ubuntu `ib_write_bw` manual](https://manpages.ubuntu.com/manpages/noble/man1/ib_write_bw.1.html)
- [Linux kernel NFS/RDMA documentation](https://docs.kernel.org/admin-guide/nfs/nfs-rdma.html)
- [BeeGFS RDMA support](https://doc.beegfs.io/latest/advanced_topics/rdma_support.html)
- [SPDK NVMe-oF RDMA target](https://spdk.io/doc/nvmf.html)
