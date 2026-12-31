"""Pure calculations for the private X11 observer. No process access at import."""
import math
from statistics import median


def require(ok, message):
    if not ok:
        raise ValueError(message)


def cpu_fields(line, pid, parent=None):
    # Linux /proc/PID/stat fields 14–17 and 22. comm in parentheses can
    # itself contain spaces, newlines or closing parentheses.
    prefix, separator, tail = line.rpartition(") ")
    cols = tail.split()
    require(separator and prefix.startswith(f"{pid} (") and len(cols) >= 20 and cols[0] != "Z",
            "Missing or exited Linux process")
    require(parent is None or int(cols[1]) == parent, "Process parent changed during sampling")
    own = int(cols[11]) + int(cols[12])
    waited = int(cols[13]) + int(cols[14])
    start = int(cols[19])
    require(min(own, waited) >= 0 and start > 0, "Incomplete Linux process counters")
    return dict(start_ticks=start, self_ticks=own, waited_ticks=waited)


def cpu_sample(rows, seconds, ticks):
    identities = {(row["pid"], row["start_ticks"]) for row in rows}
    require(rows and len(identities) == len(rows) and len({r["pid"] for r in rows}) == len(rows),
            "Repeated or missing process")
    require(type(ticks) is int and ticks > 0 and math.isfinite(seconds) and seconds > 0, "Invalid observer clock")
    require(all(type(row[k]) is int and row[k] >= 0 for row in rows for k in ("self_ticks", "waited_ticks")),
            "Invalid sample")
    return dict(sample_s=round(seconds, 6), hz=ticks,
                counters={(r["pid"], r["start_ticks"]): (r["self_ticks"], r["waited_ticks"]) for r in rows})


def cpu_interval(first, last):
    a, b = first["counters"], last["counters"]
    elapsed = last["sample_s"] - first["sample_s"]
    require(elapsed >= 4.5 and first["hz"] == last["hz"], "Incomplete idle interval")
    scale = 1000 / last["hz"]
    own = sum(row[0] for row in b.values())
    waited = sum(row[1] for row in b.values())
    out = dict(clock_hz=last["hz"], observed_s=round(elapsed, 6),
               live_cpu_ms=round(own * scale, 3), waited_cpu_ms=round(waited * scale, 3),
               departed=len(a.keys() - b.keys()), joined=len(b.keys() - a.keys()),
               idle_cpu_ms=None, idle_one_core_pct=None)
    # Never infer an idle improvement by subtracting a vanished process. A
    # different start tick with the same PID also invalidates the interval.
    if a.keys() != b.keys():
        return out
    require(all(x >= y for key in b for x, y in zip(b[key], a[key])), "Regressing CPU counters")
    delta_ms = sum(sum(b[k]) - sum(a[k]) for k in b) * scale
    out.update(idle_cpu_ms=round(delta_ms, 3), idle_one_core_pct=round(delta_ms / (10 * elapsed), 4))
    return out


def summarize(trials):
    require([r["trial"] for r in trials] == [1, 2, 3], "Need three distinct fresh profiles")
    for r in trials:
        require(0 < r["window_s"] <= r["nonblank_s"] <= r["sample_s"], "Inconsistent launch times")
        require({"WebKitNetworkPr", "WebKitWebProces"} <= {p["name"] for p in r["processes"]},
                "WebKit subprocesses absent")
        for kind in ("Pss", "Rss"):
            total = r[kind.lower() + "_kib"]
            require(total > 0 and total == sum(p[kind] for p in r["processes"]), "Incomplete memory sample")
        require(r["rss_kib"] >= r["pss_kib"], "Invalid proportional memory")
        # Recompute the observation from both original sets of counters.
        a = cpu_sample(r["idle_start"], r["idle_start_s"], r["cpu"]["clock_hz"])
        b = cpu_sample(r["processes"], r["sample_s"], r["cpu"]["clock_hz"])
        require(cpu_interval(a, b) == r["cpu"], "CPU interval mismatch")
    summary = {key: median(r[key] for r in trials) for key in ("window_s", "nonblank_s", "pss_kib", "rss_kib")}
    for key in ("live_cpu_ms", "waited_cpu_ms", "idle_cpu_ms", "idle_one_core_pct"):
        values = [r["cpu"][key] for r in trials]
        summary[key] = median(values) if None not in values else None
    return summary
