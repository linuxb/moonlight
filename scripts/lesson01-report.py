#!/usr/bin/env python3
"""Build an offline evidence report. Never infer missing measurements."""
import csv
import html
import re
import statistics
import sys
from pathlib import Path


def fields(path):
    text = path.read_text()
    values = dict(re.findall(r"^(\w+)=(.+)$", text, re.M))
    latency = re.search(r"latency_us avg=([\d.]+) p50=([\d.]+) p95=([\d.]+) p99=([\d.]+) max=([\d.]+)", text)
    if not latency:
        raise ValueError(f"Missing latency summary: {path.name}")
    values.update(zip(("avg", "p50", "p95", "p99", "max"), map(float, latency.groups())))
    return values, text


def socket_calls(text):
    calls = 0
    found = False
    for line in text.splitlines():
        parts = line.split()
        if len(parts) in (5, 6) and parts[-1] in {"sendto", "recvfrom", "sendmsg", "recvmsg"}:
            calls += int(parts[3])
            found = True
    if not found:
        raise ValueError("Missing strace socket syscall evidence")
    return calls


def build(directory):
    rows = []
    distributions = {}
    for log in sorted(directory.glob("lesson01-*-r*-client.log")):
        label, repeat = re.fullmatch(r"lesson01-(.+)-r(\d+)-client.log", log.name).groups()
        prefix = directory / f"lesson01-{label}-r{repeat}"
        value, _ = fields(log)
        traced, trace_text = fields(Path(f"{prefix}-strace.log"))
        server = Path(f"{prefix}-server.log").read_text()
        expected = int(value["rounds"]) + int(value["warmup"]) + int(traced["rounds"])
        actual = re.search(r"^server_total_frames=(\d+)$", server, re.M)
        if not actual or int(actual[1]) != expected:
            raise ValueError(f"Server frame accounting mismatch: {prefix.name}")
        for key in ("write_mode", "payload_bytes", "nodelay"):
            if value[key] != traced[key]:
                raise ValueError(f"Trace configuration mismatch: {prefix.name}: {key}")
        with Path(f"{prefix}-samples.csv").open() as source:
            samples = list(csv.DictReader(source))
        if len(samples) != int(value["rounds"]):
            raise ValueError(f"Sample count mismatch: {prefix.name}")
        if any(int(sample["sequence"]) != index for index, sample in enumerate(samples)):
            raise ValueError(f"Sample sequence mismatch: {prefix.name}")
        distributions.setdefault(label, []).extend(float(sample["latency_ns"]) / 1000 for sample in samples)
        rows.append(dict(case=label, repeat=int(repeat), mode=value["write_mode"],
                         payload=int(value["payload_bytes"]), nodelay=value["nodelay"],
                         rounds=int(value["rounds"]), p50=value["p50"], p99=value["p99"],
                         ops=float(value["throughput_ops_per_sec"]),
                         socket_calls_per_op=socket_calls(trace_text) / int(traced["rounds"]),
                         prefix=prefix.name))
    if not rows:
        raise ValueError("No comparison evidence found; legacy logs are not comparison runs")
    cases = sorted(set(row["case"] for row in rows))
    if set(cases) != {"split", "coalesced", "large"}:
        raise ValueError("Incomplete suite: split, coalesced, and large evidence is required")
    repeat_sets = [{r["repeat"] for r in rows if r["case"] == case} for case in cases]
    if any(item != repeat_sets[0] for item in repeat_sets):
        raise ValueError("Incomplete suite: repeat sets differ")
    configs = {(r["mode"], r["payload"], r["nodelay"]) for r in rows if r["case"] == "split"}
    if len(configs) != 1:
        raise ValueError("Baseline configuration differs between repeats")
    baseline_mode, baseline_payload, baseline_nodelay = next(iter(configs))
    for r in rows:
        expected_mode = "coalesced" if r["case"] == "coalesced" else "split"
        expected_payload = 4096 if r["case"] == "large" else baseline_payload
        if r["mode"] != expected_mode or r["payload"] != expected_payload or r["nodelay"] != baseline_nodelay:
            raise ValueError("Cases do not isolate the planned variables")
    with (directory / "lesson01-summary.csv").open("w", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    colors = {"split": "#2563eb", "coalesced": "#b45309", "large": "#047857"}
    charts = []
    for metric, unit in (("p50", "microseconds (lower is better)"), ("p99", "microseconds (lower is better)"),
                         ("ops", "operations/s (higher is better)"), ("socket_calls_per_op", "client socket syscalls/operation")):
        maximum = max(r[metric] for r in rows) * 1.15 or 1
        svg = [f'<svg viewBox="0 0 600 200" role="img" aria-label="{metric}: median and run range"><title>{metric}: median and run range</title>']
        for i, case in enumerate(cases):
            values = [r[metric] for r in rows if r["case"] == case]
            median = statistics.median(values)
            y = 35 + i * 55
            scale = lambda v: 125 + v / maximum * 370
            svg.append(f'<text x="0" y="{y+5}">{case}</text><rect x="125" y="{y-10}" width="{scale(median)-125:.2f}" height="20" fill="{colors[case]}"/>')
            svg.append(f'<path d="M {scale(min(values)):.2f} {y} H {scale(max(values)):.2f}" stroke="#111" stroke-width="2"/>')
            svg.append(f'<text x="500" y="{y+5}">{median:.2f}</text>')
        svg.append(f'<text x="125" y="190">0 · {html.escape(unit)}</text></svg>')
        charts.append(f'<section><h2>{metric}</h2>{"".join(svg)}</section>')
    maximum = max(max(samples) for samples in distributions.values()) or 1
    svg = ['<svg viewBox="0 0 640 310" role="img" aria-label="Empirical RTT cumulative distribution"><title>Empirical RTT cumulative distribution</title><path d="M 70 20 V 250 H 600" fill="none" stroke="#555"/>']
    for case, samples in sorted(distributions.items()):
        ordered = sorted(samples)
        points = [(70 + ordered[0]/maximum*530, 250)]
        for percent in range(1, 101):
            index = min(len(ordered)-1, (len(ordered)*percent+99)//100-1)
            points.append((70+ordered[index]/maximum*530, 250-percent*2.3))
        svg.append(f'<polyline points="{" ".join(f"{x:.2f},{y:.2f}" for x,y in points)}" fill="none" stroke="{colors[case]}" stroke-width="2"/>')
    for p in (0, 50, 100):
        svg.append(f'<text x="5" y="{255-p*2.3}">{p}%</text>')
    svg.append(f'<text x="70" y="280">0</text><text x="390" y="280">RTT microseconds · max {maximum:.1f}</text></svg>')
    chart = ''.join(svg)
    table = []
    for r in rows:
        links = ' '.join(f'<a href="{r["prefix"]}-{suffix}">{title}</a>' for suffix, title in
                         (("client.log", "timing"), ("strace.log", "trace"), ("server.log", "server"), ("samples.csv", "samples")))
        table.append(f'<tr><td>{r["case"]} / {r["repeat"]}</td><td>{r["payload"]}</td><td>{r["p50"]:.3f}</td><td>{r["p99"]:.3f}</td><td>{r["ops"]:.2f}</td><td>{r["socket_calls_per_op"]:.3f}</td><td>{links}</td></tr>')
    baseline = statistics.median(r['ops'] for r in rows if r['case'] == 'split')
    optimized = statistics.median(r['ops'] for r in rows if r['case'] == 'coalesced')
    doc = f'''<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Lesson 01 evidence</title><style>body{{font:16px system-ui;max-width:1100px;margin:auto;padding:24px;color:#172033;background:#fff}}.charts{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,430px),1fr));gap:24px}}svg{{width:100%;height:auto}}svg text{{font:16px system-ui}}table{{border-collapse:collapse;width:100%}}td,th{{padding:10px;text-align:left;border-bottom:1px solid #ddd}}.table{{overflow-x:auto}}a{{color:#174da6}}</style>
<h1>Lesson 01: hypotheses and measured evidence</h1>
<p>QEMU / virtio / guest TCP / localhost socket. Educational relative measurements; no HCA offload claim.</p>
<p>Prediction: coalescing the header and payload reduces send syscalls; its RTT benefit is an open question. Observed median throughput change: {(optimized/baseline-1)*100:+.1f}%. Coalescing includes an extra memory copy.</p>
<p>Bars show the median across runs; black lines show the observed minimum–maximum, not confidence intervals. Do not conclude a stable improvement from overlapping ranges. Traced timing is excluded from performance charts.</p>
<div class="charts">{''.join(charts)}</div><h2>RTT empirical CDF</h2>{chart}
<p>Legend: <span style="color:#2563eb">split</span>; <span style="color:#b45309">coalesced</span>; <span style="color:#047857">large</span>. CDF pools measured samples across runs and plots 100 quantiles; consult each run's p99 below.</p>
<p>Socket syscall counts include sendto/recvfrom/sendmsg/recvmsg only, measured on the client in a separate traced run. They exclude startup, stdout, and server calls. Fewer syscalls do not prove fewer packets.</p>
<div class="table"><table><thead><tr><th>Case / run</th><th>Bytes</th><th>p50 µs</th><th>p99 µs</th><th>ops/s</th><th>Calls/op</th><th>Raw evidence</th></tr></thead><tbody>{''.join(table)}</tbody></table></div>
<p><a href="lesson01-summary.csv">Summary CSV</a> · <a href="lesson01-environment.log">Environment and source hashes</a></p></html>'''
    (directory / 'lesson01-report.html').write_text(doc)
    print(f"Report: {directory / 'lesson01-report.html'}")
    for case in cases:
        case_rows = [r for r in rows if r['case'] == case]
        print(f"{case}: runs={len(case_rows)} median_p50_us={statistics.median(r['p50'] for r in case_rows):.3f} median_ops={statistics.median(r['ops'] for r in case_rows):.2f} median_socket_calls_per_op={statistics.median(r['socket_calls_per_op'] for r in case_rows):.3f}")


if __name__ == '__main__':
    try:
        if len(sys.argv) != 2:
            raise ValueError('Usage: lesson01-report.py RESULTS_DIR')
        build(Path(sys.argv[1]).resolve())
    except (ValueError, KeyError, OSError) as error:
        sys.exit(f"Report failed: {error}")
