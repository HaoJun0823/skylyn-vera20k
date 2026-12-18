"""Install/revert an opt-in trace in the exact archived v4 native sources.
Does not clone, build, execute games, or change policy. Python 3.10+.
"""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LEGACY = ROOT / "legacy/vera20k"
REVISION = "cd3087b954f2bd07f415af6eff7e91a181e0ca73"
BRAIN = "src/sim/control/brain.rs"
BOARD = "src/sim/control/board.rs"
ASSIST = "src/sim/strategy/assist/mod.rs"

def sha(data):
    return hashlib.sha256(data).hexdigest()

def replace_once(s, old, new):
    if s.count(old) != 1:
        raise ValueError(f"expected one anchor, found {s.count(old)}: {old[:100]!r}")
    return s.replace(old, new, 1)

def patch_text(path, s):
    if path == BRAIN:
        return s + r"""
// M02: opt-in native reference diagnostics, no policy writes.
pub(crate) fn migration_trace_enabled(tick: u64) -> bool {
    if std::env::var("SKYLYN_M02_TRACE").ok().as_deref() != Some("1") {
        return false;
    }
    let bound = |key: &str, default: u64| {
        std::env::var(key).ok().and_then(|s| s.parse().ok()).unwrap_or(default)
    };
    tick >= bound("SKYLYN_M02_FROM", 0) && tick <= bound("SKYLYN_M02_TO", u64::MAX)
}

pub(crate) fn migration_trace(
    stream: impl std::fmt::Debug, tick: u64, stage: &str, payload: std::fmt::Arguments<'_>
) {
    eprintln!("SKYLYN_M02\t1\tv4\t{stream:?}\t{tick}\t{stage}\t{:?}", payload.to_string());
}
"""
    if path == BOARD:
        old = "            self.brain.think(rules, &obs, &mut out);"
        s = replace_once(s, old, r"""            if crate::sim::control::brain::migration_trace_enabled(obs.tick()) {
                crate::sim::control::brain::migration_trace(owner, obs.tick(), "input", format_args!(
                    "credits={} earned={} spent={} production={} forces={} abilities={}",
                    obs.credits(), obs.earned(), obs.spent_credits(),
                    effective.production, effective.forces, effective.abilities
                ));
            }
""" + old + r"""
            if crate::sim::control::brain::migration_trace_enabled(obs.tick()) {
                crate::sim::control::brain::migration_trace(owner, obs.tick(), "proposal", format_args!(
                    "orders={:?} intents={:?} commands={:?} attachments={:?} blocked={:?} primary={:?} cohorts={:?} backup={:?} disengagements={:?}",
                    out.orders, out.intents, out.commands, out.attachments, out.blocked,
                    out.primary_for_queue, out.attack_cohorts, out.backup_attacks, out.disengagements
                ));
            }""")
        old = "        if !deferred.is_empty() { self.brain.orders_deferred(&deferred); }"
        s = replace_once(s, old, r"""        if crate::sim::control::brain::migration_trace_enabled(sim.session().tick()) {
            crate::sim::control::brain::migration_trace(owner, sim.session().tick(), "scope", format_args!(
                "suppressed={suppressed:?} deferred={deferred:?} waiting={waiting:?}"
            ));
        }
""" + old)
        old = "        if !waiting_intents.is_empty(){self.brain.intents_waiting(&waiting_intents);}"
        s = replace_once(s, old, r"""        if crate::sim::control::brain::migration_trace_enabled(tick) {
            crate::sim::control::brain::migration_trace(owner, tick, "intent_receipts", format_args!(
                "asked={asked:?} waiting={waiting_intents:?} refused={refused_intents:?}"
            ));
        }
""" + old)
        old = "        if !queued.is_empty()||!standing.is_empty(){"
        s = replace_once(s, old, r"""        if crate::sim::control::brain::migration_trace_enabled(tick) {
            crate::sim::control::brain::migration_trace(owner, tick, "actor_receipts", format_args!(
                "queued={queued:?} standing={standing:?} deferred={deferred:?} refused={refused:?}"
            ));
        }
""" + old)
        old = "        issued\n    }\n\n    /// Step this frame"
        s = replace_once(s, old, r"""        if crate::sim::control::brain::migration_trace_enabled(execute_tick) {
            crate::sim::control::brain::migration_trace(owner, execute_tick, "queued", format_args!(
                "commands={issued:?} rejected_total={} not_ready_total={}", self.rejected, self.not_ready
            ));
        }
""" + old)
        return s
    if path == ASSIST:
        old = "        performance.stamp(1);\n        let mut remaining=budget;"
        return replace_once(s, old, r"""        if crate::sim::control::brain::migration_trace_enabled(obs.tick()) {
            crate::sim::control::brain::migration_trace(obs.house(), obs.tick(), "state", format_args!(
                "honest={} yard_reserve={} quality_reserve={} site_jobs={} outpost_builds={} escorts={} repairing={} miners={} bays={} free={} committed={}",
                self.honest, self.yard_reserve, self.quality_reserve, self.site_jobs.len(),
                self.outpost_builds.len(), self.escorts.len(), self.repairing.len(),
                self.census.harvesters, self.census.refineries, budget.free, budget.committed
            ));
        }
""" + old)
    raise ValueError(path)

def variants(path):
    raw = (LEGACY / path).read_bytes()
    norm = raw.replace(b"\r\n", b"\n")
    # The uploaded legacy manifest records either LF or CRLF.
    manifest = json.loads((ROOT / "legacy/source-manifest.json").read_text(encoding="utf-8"))
    if manifest["revision"] != REVISION:
        raise ValueError("wrong reference revision")
    entry = next(e for e in manifest["files"] if e["source"] == path)
    if entry["sha256"] not in {sha(raw), sha(norm), sha(norm.replace(b"\n", b"\r\n"))}:
        raise ValueError(f"archived reference mismatch: {path}")
    patched = patch_text(path, norm.decode("utf-8")).encode("utf-8")
    return [(norm, patched), (norm.replace(b"\n", b"\r\n"), patched.replace(b"\n", b"\r\n"))]

def prepare(engine, revert=False):
    changes = []
    for path in (BRAIN, BOARD, ASSIST):
        dest = engine / path
        current = dest.read_bytes()
        pairs = variants(path)
        if revert:
            pairs = [(b, a) for a, b in pairs]
        if any(current == b for a, b in pairs):
            continue  # already in requested state
        match = next(((a,b) for a,b in pairs if current == a), None)
        if match is None:
            raise ValueError(f"refusing to overwrite non-reference source: {dest}")
        changes.append((dest, *match))
    return changes

def apply(engine, revert=False, check=False):
    changes = prepare(engine, revert)
    # Validate every file before the first write; rollback on ordinary I/O errors.
    done = []
    if not check:
        try:
            for dest, old, new in changes:
                if dest.read_bytes() != old:
                    raise ValueError(f"concurrent change: {dest}")
                done.append((dest, old))
                dest.write_bytes(new)
        except Exception:
            for dest, old in reversed(done):
                dest.write_bytes(old)
            raise
    return len(changes)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path, help="separate native v4 checkout at the reference commit")
    parser.add_argument("--revert", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    print(f"validated changes: {apply(args.engine, args.revert, args.check)}; check_only={args.check}")
    print("No compilation or game execution performed.")

if __name__ == "__main__":
    main()
