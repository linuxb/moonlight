# Your Learning Roadmap

You do not need to write code. The assistant prepares each experiment; you predict,
run, change parameters, and use measured evidence to revise your model.

| Stage | Lab | Question to verify | Current state |
|---|---|---|---|
| TCP baseline | [01](./01-tcp-baseline.md) | Do fewer send syscalls improve small-request RTT? | Experiment ready; nine timing runs verified |
| TCP improvements | 02 | How do batching and bounded queues trade throughput, tail latency and memory? | Planned |
| RDMA discovery | 03 | Does a visible device mean the intended path works? | Planned |
| Resource ownership | 04 | What does registration cost, and what does reuse retain? | Planned |
| Reliable messaging | 05 | What happens when receive credits run out? | Planned |
| Connection setup | 06 | Which CM event locates a connection failure? | Planned |
| One-sided access | 07 | What progresses while the remote application is paused? | Planned |
| Completion strategy | 08 | When does polling justify its CPU cost? | Planned |
| Single replica | 09 | Does a transport win survive full file-operation costs? | Planned |
| Correctness under faults | 10 | Can crashes, retries and stale writers publish wrong state? | Planned |
| Existing systems | 11 | How does workload and storage backend change NFS/TCP vs NFS/RDMA? | Planned |
| Physical hardware | 12 | Which RXE conclusions survive real HCAs? | Planned; hardware required |

Read the [full planning document](./learning-roadmap.md) for each lab's hypotheses,
prepared variants, metrics, debugging evidence, visualization, acceptance criteria,
parameter exercises, dependencies and applicability boundaries.

Read the [existing-lab audit](./lab-audit.md) for what exists and what the evidence proves.
Read the [mastery question bank](./mastery-questions.md) for the Socratic comprehension questions that verify understanding of each lab without requiring hand-written code.
Lab 02 is implemented only after Lab 01 has been run and discussed; Labs 02–12 have no
runnable lesson commands yet.

Start:

```bash
./labctl roadmap
./labctl lesson-01
```

The Lab 01 command prepares code on both guests, runs paired comparisons, retains raw
logs/samples, generates an offline report, and shuts the VMs down. Open the printed
`lesson01-report.html` after recording your predictions.
