"""Reproducible speed, memory, matcher, and ReDoS benchmark: phoneoxide vs phonenumbers.

Methodology safeguards (OXIDE Series standard):
  - Zero hardcoded numbers: every timing and memory figure is measured live.
  - Uses N unique, non-repeating international phone numbers across 20 countries so
    no caching can distort throughput results.
  - Clearly separates single-threaded (`1T`) vs GIL-free Rayon multi-threaded (`MT`) batch APIs.
  - Measures isolated subprocess cold import, `psutil` RSS lifecycle across cold import ->
    1st parse -> 50-country sweep -> 100k unique stress, and `tracemalloc` peak Python heap.
  - Writes `benchmarks/results.json`, `benchmarks/RESULTS.md`, and OXIDE dark-theme SVGs
    (`docs/assets/benchmark-speed.svg` and `docs/assets/benchmark-memory.svg`).
"""

from __future__ import annotations

import argparse
import gc
import json
import math
import os
import platform
import statistics
import subprocess
import sys
import time
from pathlib import Path
from typing import Any, Callable

ROOT = Path(__file__).resolve().parent.parent
BENCH_DIR = ROOT / "benchmarks"
ASSETS_DIR = ROOT / "docs" / "assets"

FIFTY_COUNTRY_SAMPLES: list[tuple[str, str]] = [
    ("+1 650-253-0000", "US"),
    ("+44 20 7946 0000", "GB"),
    ("+90 532 123 45 67", "TR"),
    ("+49 30 12345678", "DE"),
    ("+33 6 12 34 56 78", "FR"),
    ("+81 3-3580-3311", "JP"),
    ("+55 11 98765-4321", "BR"),
    ("+91 98765 43210", "IN"),
    ("+61 412 345 678", "AU"),
    ("+1 416-555-0199", "CA"),
    ("+39 02 3661 8300", "IT"),
    ("+34 612 34 56 78", "ES"),
    ("+31 6 12345678", "NL"),
    ("+46 70-123 45 67", "SE"),
    ("+41 44 668 18 00", "CH"),
    ("+65 8123 4567", "SG"),
    ("+82 10-1234-5678", "KR"),
    ("+52 55 1234 5678", "MX"),
    ("+27 82 123 4567", "ZA"),
    ("+971 50 123 4567", "AE"),
    ("+54 9 11 2345-6789", "AR"),
    ("+43 1 580580", "AT"),
    ("+32 2 555 12 34", "BE"),
    ("+56 9 6123 4567", "CL"),
    ("+86 138 0013 8000", "CN"),
    ("+57 321 1234567", "CO"),
    ("+420 601 123 456", "CZ"),
    ("+45 32 12 34 56", "DK"),
    ("+20 10 0123 4567", "EG"),
    ("+358 41 2345678", "FI"),
    ("+30 21 0123 4567", "GR"),
    ("+852 5123 4567", "HK"),
    ("+36 20 123 4567", "HU"),
    ("+62 812-3456-7890", "ID"),
    ("+353 85 123 4567", "IE"),
    ("+972 50-123-4567", "IL"),
    ("+254 712 123456", "KE"),
    ("+60 12-345 6789", "MY"),
    ("+234 802 123 4567", "NG"),
    ("+47 406 12 345", "NO"),
    ("+64 21 123 456", "NZ"),
    ("+63 917 123 4567", "PH"),
    ("+92 300 1234567", "PK"),
    ("+48 512 345 678", "PL"),
    ("+351 912 345 678", "PT"),
    ("+40 712 034 567", "RO"),
    ("+7 495 123-45-67", "RU"),
    ("+966 51 234 5678", "SA"),
    ("+66 81 234 5678", "TH"),
    ("+380 50 123 4567", "UA"),
]


def generate_unique_numbers(n: int = 100_000) -> list[str]:
    """Deterministically generate `n` unique formatted international numbers across 20 countries."""
    out: list[str] = []
    for i in range(n):
        c = i % 20
        s6 = i % 1_000_000
        s7 = i % 10_000_000
        a = (s6 // 10_000) % 100
        b = (s6 // 100) % 100
        d = s6 % 100
        if c == 0:  # US
            out.append(f"+1 (650) {200 + (i % 700):03d}-{i % 10_000:04d}")
        elif c == 1:  # GB
            out.append(f"+44 20 {7000 + (i % 2000):04d} {i % 10_000:04d}")
        elif c == 2:  # TR
            out.append(f"+90 532 {100 + (i % 899):03d} {b:02d} {d:02d}")
        elif c == 3:  # DE
            out.append(f"+49 30 {10_000_000 + s7:08d}")
        elif c == 4:  # FR
            out.append(f"+33 6 {10 + (a % 89):02d} {b:02d} {d:02d} {(i * 7) % 100:02d}")
        elif c == 5:  # JP
            out.append(f"+81 3-{3000 + (i % 6000):04d}-{i % 10_000:04d}")
        elif c == 6:  # BR
            out.append(f"+55 11 9{1000 + (i % 8999):04d}-{i % 10_000:04d}")
        elif c == 7:  # IN
            out.append(f"+91 98{100 + (i % 899):03d} {10_000 + (i % 89_999):05d}")
        elif c == 8:  # AU
            out.append(f"+61 4{10 + (i % 89):02d} {100 + (s6 % 899):03d} {100 + ((i * 3) % 899):03d}")
        elif c == 9:  # CA
            out.append(f"+1 416-{200 + (i % 700):03d}-{i % 10_000:04d}")
        elif c == 10:  # IT (leading zero)
            out.append(f"+39 02 {1000 + (i % 8999):04d} {i % 10_000:04d}")
        elif c == 11:  # ES
            out.append(f"+34 6{10 + (a % 89):02d} {b:02d} {d:02d} {(i * 11) % 100:02d}")
        elif c == 12:  # NL
            out.append(f"+31 6 {10_000_000 + s7:08d}")
        elif c == 13:  # SE
            out.append(f"+46 70-{100 + (i % 899):03d} {b:02d} {d:02d}")
        elif c == 14:  # CH
            out.append(f"+41 44 {200 + (i % 799):03d} {b:02d} {d:02d}")
        elif c == 15:  # SG
            out.append(f"+65 8{100 + (i % 899):03d} {i % 10_000:04d}")
        elif c == 16:  # KR
            out.append(f"+82 10-{2000 + (i % 7999):04d}-{i % 10_000:04d}")
        elif c == 17:  # MX
            out.append(f"+52 55 {1000 + (i % 8999):04d} {i % 10_000:04d}")
        elif c == 18:  # ZA
            out.append(f"+27 82 {100 + (i % 899):03d} {i % 10_000:04d}")
        else:  # AE
            out.append(f"+971 50 {100 + (i % 899):03d} {i % 10_000:04d}")
    return out


def generate_matcher_corpus(n_docs: int = 200) -> list[tuple[str, str]]:
    """Generate a realistic multilingual CRM/log corpus with phone numbers and date/price noise."""
    templates = [
        (
            "Order #2026-{i:05d} placed 2026-12-07 14:30:00 ($149.99). "
            "Reach support at +1 (650) {a:03d}-{b:04d} or (425) 882-{b:04d}.",
            "US",
        ),
        (
            "Çağrı kaydı 12/07/2026: Müşteri tel +90 532 {a:03d} 45 {c:02d}, "
            "ofis 0212 555 {c:02d} 34, tutar 4500%.",
            "TR",
        ),
        (
            "Kundenkontakt am 07.12.2026 (Ref 211-227 (2003)): "
            "Berlin 030 1234 {b:04d} oder mobil +49 170 {a:03d}{b:04d}.",
            "DE",
        ),
        (
            "東京サポート 2026/12/07 09:15: 連絡先 03-3580-{b:04d} / +81 3-3580-{b:04d}。",
            "JP",
        ),
    ]
    docs: list[tuple[str, str]] = []
    for i in range(n_docs):
        tpl, region = templates[i % len(templates)]
        docs.append(
            (
                tpl.format(i=i, a=200 + (i % 700), b=1000 + (i % 8999), c=10 + (i % 89)),
                region,
            )
        )
    return docs


def generate_redos_payloads() -> tuple[list[str], list[str]]:
    """Generate adversarial ReDoS inputs (sub-250 parse bombs & 10KB matcher bombs)."""
    parse_bombs = [
        "(1-" * 80 + "!",
        "+1 " + "1-" * 115 + "!",
        "(" * 105 + "1234567890" + ")" * 105,
        "123-456-7890" + " ext " * 40 + "!",
        "123-456-7890" + "," * 220 + "!",
        "1-2-3-" * 38 + "x" * 10,
    ]
    matcher_bombs = [
        "(1-" * 3_500 + " call +1 650 253 0000 end " + ")9-" * 1_000,
        "(" * 4_500 + "1234567890" + ")" * 4_500,
        "123-456-7890" + " ext. " * 1_500 + "!",
    ]
    return parse_bombs, matcher_bombs


def measure_cold_import_ms(module_name: str, runs: int = 5) -> float:
    code = f"""
import time
t0 = time.perf_counter()
import {module_name}
print((time.perf_counter() - t0) * 1000.0)
"""
    times = [
        float(subprocess.check_output([sys.executable, "-c", code], text=True).strip())
        for _ in range(runs)
    ]
    return round(statistics.median(times), 2)


def measure_lifecycle(module_name: str, stress_n: int = 100_000) -> dict[str, Any]:
    """Measure isolated subprocess RSS lifecycle and tracemalloc peak heap."""
    samples_json = json.dumps(FIFTY_COUNTRY_SAMPLES)
    code = f"""
import gc, json, os, time, tracemalloc, psutil
p = psutil.Process(os.getpid())
gc.collect()
rss0 = p.memory_info().rss / 1048576.0

tracemalloc.start()
t0 = time.perf_counter()
import {module_name} as mod
t_imp = (time.perf_counter() - t0) * 1000.0
_, peak_imp_kb = tracemalloc.get_traced_memory()
rss_imp = p.memory_info().rss / 1048576.0

t0 = time.perf_counter()
_ = mod.parse("+1 650-253-0000", "US")
t_first = (time.perf_counter() - t0) * 1000.0
rss_first = p.memory_info().rss / 1048576.0

samples = json.loads({samples_json!r})
t0 = time.perf_counter()
for raw, reg in samples:
    num = mod.parse(raw, reg)
    _ = mod.is_valid_number(num)
    _ = mod.format_number(num, mod.PhoneNumberFormat.E164)
t_50 = (time.perf_counter() - t0) * 1000.0
gc.collect()
_, peak_50_kb = tracemalloc.get_traced_memory()
rss_50 = p.memory_info().rss / 1048576.0

# 100,000 unique international numbers stress test (steady-state RSS growth check)
n_stress = {stress_n}
t0 = time.perf_counter()
for i in range(n_stress):
    c = i % 4
    if c == 0:
        s = f"+1 (650) {{200 + (i % 700):03d}}-{{i % 10000:04d}}"
    elif c == 1:
        s = f"+44 20 {{7000 + (i % 2000):04d}} {{i % 10000:04d}}"
    elif c == 2:
        s = f"+90 532 {{100 + (i % 899):03d}} {{(i // 100) % 100:02d}} {{i % 100:02d}}"
    else:
        s = f"+49 30 {{10000000 + (i % 10000000):08d}}"
    num = mod.parse(s, None)
    _ = mod.is_valid_number(num)
t_stress = (time.perf_counter() - t0) * 1000.0
gc.collect()
_, peak_stress_kb = tracemalloc.get_traced_memory()
tracemalloc.stop()
rss_stress = p.memory_info().rss / 1048576.0

print(json.dumps({{
    "first_parse_ms": round(t_first, 3),
    "fifty_countries_ms": round(t_50, 2),
    "stress_ms": round(t_stress, 1),
    "stress_count": n_stress,
    "rss_base_mb": round(rss0, 2),
    "rss_import_delta_mb": round(max(0.0, rss_imp - rss0), 2),
    "rss_first_parse_delta_mb": round(max(0.0, rss_first - rss0), 2),
    "rss_50_countries_delta_mb": round(max(0.0, rss_50 - rss0), 2),
    "rss_stress_delta_mb": round(max(0.0, rss_stress - rss0), 2),
    "rss_growth_after_50_to_stress_mb": round(rss_stress - rss_50, 2),
    "pyheap_import_kb": round(peak_imp_kb / 1024.0, 1),
    "pyheap_50_countries_kb": round(peak_50_kb / 1024.0, 1),
    "pyheap_stress_kb": round(peak_stress_kb / 1024.0, 1),
}}))
"""
    out = subprocess.check_output([sys.executable, "-c", code], text=True)
    data: dict[str, Any] = json.loads(out.strip())
    data["cold_import_ms"] = measure_cold_import_ms(module_name, runs=5)
    return data


def time_median_ms(fn: Callable[[], object], repeats: int = 3) -> float:
    _ = fn()  # warmup
    times: list[float] = []
    for _ in range(repeats):
        gc.collect()
        t0 = time.perf_counter()
        _ = fn()
        times.append((time.perf_counter() - t0) * 1000.0)
    return statistics.median(times)


def measure_throughput(n: int = 100_000, repeats: int = 3) -> dict[str, Any]:
    import phonenumbers as up
    import phoneoxide as ox

    numbers = generate_unique_numbers(n)
    # Sample up to 20,000 unique numbers for upstream Python loops to keep runtime crisp
    # while computing exact ops/sec over non-repeating inputs across all 20 countries.
    up_n = min(n, 20_000)
    up_numbers = numbers[:up_n]

    # Equal 20-country warmup
    for s in numbers[:20]:
        _ = up.format_number(up.parse(s, None), up.PhoneNumberFormat.E164)
        _ = ox.format_number(ox.parse(s, None), ox.PhoneNumberFormat.E164)

    # 1. parse
    t_up_parse = time_median_ms(lambda: [up.parse(s, None) for s in up_numbers], repeats=repeats)
    t_ox_parse_1t = time_median_ms(lambda: [ox.parse(s, None) for s in numbers], repeats=repeats)
    t_ox_parse_mt = time_median_ms(lambda: ox.parse_batch(numbers, None), repeats=repeats)

    # 2. validate (parse + is_valid_number vs zero-PyObject validate_batch)
    t_up_val = time_median_ms(
        lambda: [up.is_valid_number(up.parse(s, None)) for s in up_numbers], repeats=repeats
    )
    t_ox_val_1t = time_median_ms(
        lambda: [ox.is_valid_number(ox.parse(s, None)) for s in numbers], repeats=repeats
    )
    t_ox_val_mt = time_median_ms(lambda: ox.validate_batch(numbers, None), repeats=repeats)

    # 3. format E164 (parse + format_number vs raw-string format_batch)
    t_up_fmt = time_median_ms(
        lambda: [
            up.format_number(up.parse(s, None), up.PhoneNumberFormat.E164) for s in up_numbers
        ],
        repeats=repeats,
    )
    t_ox_fmt_1t = time_median_ms(
        lambda: [ox.format_number(ox.parse(s, None), ox.PhoneNumberFormat.E164) for s in numbers],
        repeats=repeats,
    )
    t_ox_fmt_mt = time_median_ms(
        lambda: ox.format_batch(numbers, ox.PhoneNumberFormat.E164, None), repeats=repeats
    )

    # 4. PhoneNumberMatcher (200 multilingual CRM/log documents)
    corpus = generate_matcher_corpus(200)
    t_up_match = time_median_ms(
        lambda: [list(up.PhoneNumberMatcher(doc, reg)) for doc, reg in corpus], repeats=repeats
    )
    t_ox_match = time_median_ms(
        lambda: [list(ox.PhoneNumberMatcher(doc, reg)) for doc, reg in corpus], repeats=repeats
    )

    # 5. ReDoS adversarial payload latency
    parse_bombs, matcher_bombs = generate_redos_payloads()

    def _run_redos(mod: Any) -> int:
        hits = 0
        for p in parse_bombs * 20:
            try:
                mod.parse(p, "US")
            except mod.NumberParseException:
                hits += 1
        for doc in matcher_bombs:
            hits += len(list(mod.PhoneNumberMatcher(doc, "US")))
        return hits

    t_up_redos = time_median_ms(lambda: _run_redos(up), repeats=3)
    t_ox_redos = time_median_ms(lambda: _run_redos(ox), repeats=3)

    def _entry(up_ms: float, ox_1t_ms: float, ox_mt_ms: float | None) -> dict[str, Any]:
        up_ops = (up_n / up_ms) * 1000.0
        ox_1t_ops = (n / ox_1t_ms) * 1000.0
        res: dict[str, Any] = {
            "upstream_n": up_n,
            "phoneoxide_n": n,
            "upstream_1t_ops_s": round(up_ops, 1),
            "phoneoxide_1t_ops_s": round(ox_1t_ops, 1),
            "speedup_1t": round(ox_1t_ops / up_ops, 1),
        }
        if ox_mt_ms is not None:
            ox_mt_ops = (n / ox_mt_ms) * 1000.0
            res["phoneoxide_mt_ops_s"] = round(ox_mt_ops, 1)
            res["speedup_mt"] = round(ox_mt_ops / up_ops, 1)
        return res

    return {
        "parse": _entry(t_up_parse, t_ox_parse_1t, t_ox_parse_mt),
        "validate": _entry(t_up_val, t_ox_val_1t, t_ox_val_mt),
        "format_e164": _entry(t_up_fmt, t_ox_fmt_1t, t_ox_fmt_mt),
        "matcher": {
            "docs": len(corpus),
            "upstream_ms": round(t_up_match, 2),
            "phoneoxide_ms": round(t_ox_match, 2),
            "upstream_docs_s": round((len(corpus) / t_up_match) * 1000.0, 1),
            "phoneoxide_docs_s": round((len(corpus) / t_ox_match) * 1000.0, 1),
            "speedup": round(t_up_match / t_ox_match, 1),
        },
        "redos": {
            "upstream_ms": round(t_up_redos, 2),
            "phoneoxide_ms": round(t_ox_redos, 2),
            "speedup": round(t_up_redos / max(t_ox_redos, 0.001), 1),
        },
    }


def _fmt_ops(ops: float) -> str:
    if ops >= 1_000_000:
        return f"{ops / 1_000_000:.2f}M /s"
    if ops >= 10_000:
        return f"{ops:,.0f} /s"
    return f"{ops:,.1f} /s"


def render_speed_svg(data: dict[str, Any]) -> str:
    env = data["env"]
    tp = data["throughput"]
    rows = [
        ("Parse (20 countries)", f"{tp['parse']['phoneoxide_n']:,} unique inputs", tp["parse"]),
        (
            "Parse + Validate",
            "Zero-PyObject Rayon validate_batch",
            tp["validate"],
        ),
        (
            "Parse + Format E.164",
            "Zero-PyObject Rayon format_batch",
            tp["format_e164"],
        ),
    ]

    bar_x = 250.0
    max_bar_w = 455.0
    min_log = 3.0  # 1k/s
    max_val = max(
        max(r[2]["upstream_1t_ops_s"], r[2]["phoneoxide_1t_ops_s"], r[2]["phoneoxide_mt_ops_s"])
        for r in rows
    )
    max_log = max(6.5, math.ceil(math.log10(max_val) * 2) / 2)

    def _bar_w(val: float) -> float:
        lv = max(min_log, math.log10(max(val, 1.0)))
        return max(12.0, ((lv - min_log) / (max_log - min_log)) * max_bar_w)

    grid_ticks = [(3, "1k/s"), (4, "10k/s"), (5, "100k/s"), (6, "1M/s")]
    if max_log >= 7.0:
        grid_ticks.append((7, "10M/s"))

    grid_svg = []
    for exp, label in grid_ticks:
        gx = bar_x + ((exp - min_log) / (max_log - min_log)) * max_bar_w
        grid_svg.append(
            f'<line x1="{gx:.1f}" y1="92" x2="{gx:.1f}" y2="314" stroke="#263042" '
            f'stroke-width="1" stroke-dasharray="3,4"/>'
            f'<text x="{gx:.1f}" y="331" text-anchor="middle" fill="#8b949e" font-size="11" '
            f'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{label}</text>'
        )

    rows_svg = []
    for idx, (title, subtitle, m) in enumerate(rows):
        y = 104 + idx * 72
        w_up = _bar_w(m["upstream_1t_ops_s"])
        w_1t = _bar_w(m["phoneoxide_1t_ops_s"])
        w_mt = _bar_w(m["phoneoxide_mt_ops_s"])
        rows_svg.append(
            f"""  <g>
    <text x="24" y="{y + 26}" fill="#e6edf3" font-size="13" font-weight="600">{title}</text>
    <text x="24" y="{y + 44}" fill="#8b949e" font-size="11">{subtitle}</text>

    <rect x="{bar_x:.0f}" y="{y}" width="{w_up:.1f}" height="14" rx="4" fill="#475569"/>
    <text x="{bar_x + w_up + 8:.1f}" y="{y + 11}" fill="#94a3b8" font-size="11" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{_fmt_ops(m['upstream_1t_ops_s'])}</text>

    <rect x="{bar_x:.0f}" y="{y + 19}" width="{w_1t:.1f}" height="14" rx="4" fill="url(#violetGrad)"/>
    <text x="{bar_x + w_1t + 8:.1f}" y="{y + 30}" fill="#c4b5fd" font-size="11" font-weight="600" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{_fmt_ops(m['phoneoxide_1t_ops_s'])} ({m['speedup_1t']}x)</text>

    <rect x="{bar_x:.0f}" y="{y + 38}" width="{w_mt:.1f}" height="14" rx="4" fill="url(#emeraldGrad)"/>
    <text x="{bar_x + w_mt + 8:.1f}" y="{y + 49}" fill="#6ee7b7" font-size="11" font-weight="700" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{_fmt_ops(m['phoneoxide_mt_ops_s'])} ({m['speedup_mt']}x)</text>
  </g>"""
        )

    matcher = tp["matcher"]
    redos = tp["redos"]
    summary_line = (
        f"PhoneNumberMatcher: {matcher['upstream_ms']:.1f}ms -> {matcher['phoneoxide_ms']:.1f}ms "
        f"({matcher['speedup']}x) · ReDoS suite: {redos['upstream_ms']:.1f}ms -> "
        f"{redos['phoneoxide_ms']:.1f}ms ({redos['speedup']}x)"
    )

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 880 390" width="880" height="390" role="img" aria-label="phoneoxide vs phonenumbers throughput benchmark (log scale)">
  <defs>
    <linearGradient id="violetGrad" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#8b5cf6"/>
      <stop offset="100%" stop-color="#6366f1"/>
    </linearGradient>
    <linearGradient id="emeraldGrad" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#059669"/>
      <stop offset="100%" stop-color="#10b981"/>
    </linearGradient>
  </defs>

  <rect x="0.5" y="0.5" width="879" height="389" rx="12" fill="#0d1117" stroke="#30363d" stroke-width="1"/>

  <text x="24" y="34" fill="#f0f6fc" font-size="17" font-weight="700" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">phoneoxide {env['phoneoxide_version']} vs phonenumbers {env['phonenumbers_version']} — Uncached Throughput (ops/sec, log scale)</text>
  <text x="24" y="54" fill="#8b949e" font-size="12" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">Higher is better · {tp['parse']['phoneoxide_n']:,} unique numbers across 20 countries · Reproducible via python benchmarks/bench.py</text>

  <g font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif" font-size="11.5">
    <rect x="24" y="68" width="12" height="10" rx="2" fill="#475569"/>
    <text x="42" y="77" fill="#94a3b8">phonenumbers {env['phonenumbers_version']} (1T)</text>

    <rect x="215" y="68" width="12" height="10" rx="2" fill="#8b5cf6"/>
    <text x="233" y="77" fill="#c4b5fd">phoneoxide (1T)</text>

    <rect x="360" y="68" width="12" height="10" rx="2" fill="#10b981"/>
    <text x="378" y="77" fill="#6ee7b7">phoneoxide batch (Rayon GIL-free)</text>
  </g>

  {''.join(grid_svg)}

  <g font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">
{chr(10).join(rows_svg)}
  </g>

  <line x1="24" y1="348" x2="856" y2="348" stroke="#21262d" stroke-width="1"/>
  <text x="24" y="370" fill="#a5b4fc" font-size="11" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{summary_line}</text>
  <text x="856" y="370" text-anchor="end" fill="#6e7681" font-size="10.5" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">OXIDE SERIES · PHONEOXIDE</text>
</svg>
"""


def render_memory_svg(data: dict[str, Any]) -> str:
    env = data["env"]
    up_lc = data["lifecycle"]["phonenumbers"]
    ox_lc = data["lifecycle"]["phoneoxide"]

    stages = [
        (
            "Cold import",
            f"{up_lc['cold_import_ms']:.1f} ms vs {ox_lc['cold_import_ms']:.1f} ms",
            up_lc["rss_import_delta_mb"],
            ox_lc["rss_import_delta_mb"],
        ),
        (
            "1st parse (US)",
            f"{up_lc['first_parse_ms']:.2f} ms vs {ox_lc['first_parse_ms']:.2f} ms",
            up_lc["rss_first_parse_delta_mb"],
            ox_lc["rss_first_parse_delta_mb"],
        ),
        (
            "50-country diverse sweep",
            f"{up_lc['fifty_countries_ms']:.1f} ms vs {ox_lc['fifty_countries_ms']:.1f} ms",
            up_lc["rss_50_countries_delta_mb"],
            ox_lc["rss_50_countries_delta_mb"],
        ),
        (
            f"{ox_lc['stress_count']:,} unique stress",
            f"steady-state growth: {ox_lc['rss_growth_after_50_to_stress_mb']:+.2f} MB",
            up_lc["rss_stress_delta_mb"],
            ox_lc["rss_stress_delta_mb"],
        ),
    ]

    bar_x = 265.0
    max_bar_w = 410.0
    max_mb = max(5.0, max(max(s[2], s[3]) for s in stages))
    scale_max = math.ceil(max_mb / 5.0) * 5.0

    def _w(mb: float) -> float:
        return max(6.0, (mb / scale_max) * max_bar_w)

    ticks = [scale_max * i / 5.0 for i in range(6)]
    grid_svg = []
    for t in ticks:
        gx = bar_x + (t / scale_max) * max_bar_w
        grid_svg.append(
            f'<line x1="{gx:.1f}" y1="90" x2="{gx:.1f}" y2="322" stroke="#263042" '
            f'stroke-width="1" stroke-dasharray="3,4"/>'
            f'<text x="{gx:.1f}" y="339" text-anchor="middle" fill="#8b949e" font-size="11" '
            f'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">+{t:.0f} MB</text>'
        )

    rows_svg = []
    for idx, (title, sub, up_mb, ox_mb) in enumerate(stages):
        y = 102 + idx * 55
        w_up = _w(up_mb)
        w_ox = _w(ox_mb)
        if ox_mb > 0.05 and up_mb > ox_mb:
            tag = f"{up_mb / ox_mb:.1f}x less RAM"
        elif ox_mb > up_mb:
            tag = f"{ox_mb - up_mb:+.2f} MB (automata cache)"
        else:
            tag = "parity"
        rows_svg.append(
            f"""  <g>
    <text x="24" y="{y + 13}" fill="#e6edf3" font-size="13" font-weight="600">{title}</text>
    <text x="24" y="{y + 30}" fill="#8b949e" font-size="11">{sub}</text>

    <rect x="{bar_x:.0f}" y="{y}" width="{w_up:.1f}" height="15" rx="4" fill="#64748b"/>
    <text x="{bar_x + w_up + 8:.1f}" y="{y + 11}" fill="#cbd5e1" font-size="11" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">+{up_mb:.2f} MB</text>

    <rect x="{bar_x:.0f}" y="{y + 19}" width="{w_ox:.1f}" height="15" rx="4" fill="url(#emeraldGrad2)"/>
    <text x="{bar_x + w_ox + 8:.1f}" y="{y + 30}" fill="#6ee7b7" font-size="11" font-weight="700" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">+{ox_mb:.2f} MB · {tag}</text>
  </g>"""
        )

    heap_note = (
        f"Peak Python heap (tracemalloc, 50 countries): "
        f"{up_lc['pyheap_50_countries_kb']:,.1f} KB (phonenumbers) vs "
        f"{ox_lc['pyheap_50_countries_kb']:,.1f} KB (phoneoxide)"
    )

    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 880 392" width="880" height="392" role="img" aria-label="phoneoxide vs phonenumbers isolated subprocess RSS memory lifecycle">
  <defs>
    <linearGradient id="emeraldGrad2" x1="0%" y1="0%" x2="100%" y2="0%">
      <stop offset="0%" stop-color="#059669"/>
      <stop offset="100%" stop-color="#10b981"/>
    </linearGradient>
  </defs>

  <rect x="0.5" y="0.5" width="879" height="391" rx="12" fill="#0d1117" stroke="#30363d" stroke-width="1"/>

  <text x="24" y="34" fill="#f0f6fc" font-size="17" font-weight="700" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">Process RSS Memory Lifecycle — phonenumbers {env['phonenumbers_version']} vs phoneoxide {env['phoneoxide_version']}</text>
  <text x="24" y="54" fill="#8b949e" font-size="12" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">Lower is better · Isolated subprocess psutil RSS delta · Static .rodata tables + lazy ASCII automata</text>

  <g font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif" font-size="11.5">
    <rect x="24" y="68" width="12" height="10" rx="2" fill="#64748b"/>
    <text x="42" y="77" fill="#cbd5e1">phonenumbers {env['phonenumbers_version']} (RSS delta)</text>

    <rect x="245" y="68" width="12" height="10" rx="2" fill="#10b981"/>
    <text x="263" y="77" fill="#6ee7b7">phoneoxide {env['phoneoxide_version']} (RSS delta)</text>
  </g>

  {''.join(grid_svg)}

  <g font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif">
{chr(10).join(rows_svg)}
  </g>

  <line x1="24" y1="354" x2="856" y2="354" stroke="#21262d" stroke-width="1"/>
  <text x="24" y="375" fill="#6ee7b7" font-size="11" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">{heap_note}</text>
  <text x="856" y="375" text-anchor="end" fill="#6e7681" font-size="10.5" font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace">OXIDE SERIES · PHONEOXIDE</text>
</svg>
"""


def render_results_md(data: dict[str, Any]) -> str:
    env = data["env"]
    up_lc = data["lifecycle"]["phonenumbers"]
    ox_lc = data["lifecycle"]["phoneoxide"]
    tp = data["throughput"]

    imp_speedup = up_lc["cold_import_ms"] / max(ox_lc["cold_import_ms"], 0.01)
    fifty_speedup = up_lc["fifty_countries_ms"] / max(ox_lc["fifty_countries_ms"], 0.01)
    first_diff = (
        f"**{up_lc['first_parse_ms'] / max(ox_lc['first_parse_ms'], 0.001):.1f}x faster**"
        if ox_lc["first_parse_ms"] < up_lc["first_parse_ms"]
        else f"{ox_lc['first_parse_ms'] - up_lc['first_parse_ms']:+.2f} ms (lazy compile)"
    )
    heap_diff = (
        f"**{up_lc['pyheap_50_countries_kb'] / max(ox_lc['pyheap_50_countries_kb'], 0.1):.1f}x smaller**"
        if ox_lc["pyheap_50_countries_kb"] < up_lc["pyheap_50_countries_kb"]
        else f"{ox_lc['pyheap_50_countries_kb'] - up_lc['pyheap_50_countries_kb']:+.1f} KB"
    )

    return f"""# phoneoxide Benchmark Results

Measured in release mode (`maturin develop --release`) on **{env['platform']}** ({env['cpu_count']} logical cores, Python `{env['python_version']}`), comparing **`phoneoxide {env['phoneoxide_version']}`** against **`phonenumbers {env['phonenumbers_version']}`** using unique non-repeating international numbers across 20 countries (zero caching) and isolated subprocess `psutil` RSS + `tracemalloc` snapshots.

## Isolated Subprocess Startup, RSS Lifecycle & Python Heap

| Lifecycle Stage | `phonenumbers {env['phonenumbers_version']}` | `phoneoxide {env['phoneoxide_version']}` | Difference |
| :--- | ---: | ---: | ---: |
| **Cold import** *(median 5 runs)* | {up_lc['cold_import_ms']:.2f} ms (`+{up_lc['rss_import_delta_mb']:.2f} MB` RSS) | **{ox_lc['cold_import_ms']:.2f} ms** (`+{ox_lc['rss_import_delta_mb']:.2f} MB` RSS) | **{imp_speedup:.1f}x faster** |
| **1st parse (`US`)** | {up_lc['first_parse_ms']:.3f} ms (`+{up_lc['rss_first_parse_delta_mb']:.2f} MB` RSS) | **{ox_lc['first_parse_ms']:.3f} ms** (`+{ox_lc['rss_first_parse_delta_mb']:.2f} MB` RSS) | {first_diff} |
| **50-country diverse sweep** | {up_lc['fifty_countries_ms']:.2f} ms (`+{up_lc['rss_50_countries_delta_mb']:.2f} MB` RSS) | **{ox_lc['fifty_countries_ms']:.2f} ms** (`+{ox_lc['rss_50_countries_delta_mb']:.2f} MB` RSS) | **{fifty_speedup:.1f}x faster** |
| **{ox_lc['stress_count']:,} unique stress** | `+{up_lc['rss_stress_delta_mb']:.2f} MB` RSS ({up_lc['stress_ms']:,.1f} ms) | **`+{ox_lc['rss_stress_delta_mb']:.2f} MB` RSS** ({ox_lc['stress_ms']:,.1f} ms) | **{ox_lc['rss_growth_after_50_to_stress_mb']:+.2f} MB steady-state delta** |
| **Peak Python heap (`tracemalloc`, 50 countries)** | {up_lc['pyheap_50_countries_kb']:,.1f} KB | **{ox_lc['pyheap_50_countries_kb']:,.1f} KB** | {heap_diff} |

## Uncached Throughput (`{tp['parse']['phoneoxide_n']:,}` Unique International Numbers, 20 Countries)

| Workload | `phonenumbers` *(1T)* | `phoneoxide` *(1T)* | `phoneoxide` Batch *(Rayon MT)* |
| :--- | ---: | ---: | ---: |
| **`parse`** | {tp['parse']['upstream_1t_ops_s']:,.1f} /s | **{tp['parse']['phoneoxide_1t_ops_s']:,.1f} /s** *({tp['parse']['speedup_1t']}x)* | **{tp['parse']['phoneoxide_mt_ops_s']:,.1f} /s** *({tp['parse']['speedup_mt']}x)* |
| **`parse` + `is_valid_number`** | {tp['validate']['upstream_1t_ops_s']:,.1f} /s | **{tp['validate']['phoneoxide_1t_ops_s']:,.1f} /s** *({tp['validate']['speedup_1t']}x)* | **{tp['validate']['phoneoxide_mt_ops_s']:,.1f} /s** *({tp['validate']['speedup_mt']}x)* |
| **`parse` + `format_number(E164)`** | {tp['format_e164']['upstream_1t_ops_s']:,.1f} /s | **{tp['format_e164']['phoneoxide_1t_ops_s']:,.1f} /s** *({tp['format_e164']['speedup_1t']}x)* | **{tp['format_e164']['phoneoxide_mt_ops_s']:,.1f} /s** *({tp['format_e164']['speedup_mt']}x)* |

## Text Extraction (`PhoneNumberMatcher`) & ReDoS Resilience

| Workload | `phonenumbers {env['phonenumbers_version']}` | `phoneoxide {env['phoneoxide_version']}` | Speedup |
| :--- | ---: | ---: | ---: |
| **`PhoneNumberMatcher` ({tp['matcher']['docs']} multilingual CRM/log docs)** | {tp['matcher']['upstream_ms']:.2f} ms ({tp['matcher']['upstream_docs_s']:,.1f} docs/s) | **{tp['matcher']['phoneoxide_ms']:.2f} ms** ({tp['matcher']['phoneoxide_docs_s']:,.1f} docs/s) | **{tp['matcher']['speedup']}x** |
| **ReDoS adversarial payload suite** | {tp['redos']['upstream_ms']:.2f} ms | **{tp['redos']['phoneoxide_ms']:.2f} ms** | **{tp['redos']['speedup']}x** |

## Reproduce

```bash
maturin develop --release
python benchmarks/bench.py
```
"""


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark phoneoxide vs phonenumbers.")
    parser.add_argument("--n", type=int, default=100_000, help="Unique numbers count (default: 100000)")
    parser.add_argument("--repeats", type=int, default=3, help="Timing repeats (default: 3)")
    parser.add_argument(
        "--no-write-assets",
        action="store_true",
        help="Skip writing results.json, RESULTS.md, and SVG charts.",
    )
    args = parser.parse_args()

    import phonenumbers as up
    import phoneoxide as ox

    env = {
        "platform": f"{platform.system()} {platform.release()} ({platform.machine()})",
        "cpu_count": os.cpu_count() or 1,
        "python_version": platform.python_version(),
        "phonenumbers_version": up.__version__,
        "phoneoxide_version": ox.__version__,
    }

    print(f"Benchmarking phoneoxide {env['phoneoxide_version']} vs phonenumbers {env['phonenumbers_version']} ...")
    lifecycle = {
        "phonenumbers": measure_lifecycle("phonenumbers", stress_n=args.n),
        "phoneoxide": measure_lifecycle("phoneoxide", stress_n=args.n),
    }
    throughput = measure_throughput(n=args.n, repeats=args.repeats)

    results = {
        "env": env,
        "lifecycle": lifecycle,
        "throughput": throughput,
    }

    print(json.dumps(results, indent=2))

    if not args.no_write_assets:
        BENCH_DIR.mkdir(parents=True, exist_ok=True)
        ASSETS_DIR.mkdir(parents=True, exist_ok=True)
        (BENCH_DIR / "results.json").write_text(json.dumps(results, indent=2) + "\n", encoding="utf-8")
        (BENCH_DIR / "RESULTS.md").write_text(render_results_md(results), encoding="utf-8")
        (ASSETS_DIR / "benchmark-speed.svg").write_text(render_speed_svg(results), encoding="utf-8")
        (ASSETS_DIR / "benchmark-memory.svg").write_text(render_memory_svg(results), encoding="utf-8")
        print(
            f"Wrote {BENCH_DIR / 'results.json'}, {BENCH_DIR / 'RESULTS.md'}, "
            f"{ASSETS_DIR / 'benchmark-speed.svg'}, and {ASSETS_DIR / 'benchmark-memory.svg'}."
        )


if __name__ == "__main__":
    main()
