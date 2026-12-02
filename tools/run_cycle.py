#!/usr/bin/env python3
"""Run one release cycle for a task: static checks, unit tests, integration (new task),
regression (all earlier tasks), UI journeys with screenshots. Writes tests/results/<task>.json.

Usage: python3 tools/run_cycle.py T01 "Foundation"
"""
import json, os, re, shutil, signal, subprocess, sys, time, xml.etree.ElementTree as ET
from datetime import datetime, timezone, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BACKEND = ROOT / "backend"
FRONTEND = ROOT / "frontend"
RESULTS = ROOT / "tests" / "results"
IST = timezone(timedelta(hours=5, minutes=30))
DB = "postgres://postgres@localhost:5432/ubgm_test"


def sh(cmd, cwd=None, env=None, check=False, timeout=1800):
    t = time.time()
    p = subprocess.run(cmd, cwd=cwd, env=env, shell=True, capture_output=True, text=True, timeout=timeout)
    if check and p.returncode != 0:
        print(p.stdout[-4000:], p.stderr[-4000:])
        raise SystemExit(f"FAILED: {cmd}")
    return p, time.time() - t


def static_checks():
    out = []
    for name, cmd, cwd in [
        ("cargo fmt --check", "cargo fmt --all -- --check", BACKEND),
        ("cargo clippy -D warnings", "cargo clippy --all-targets -q -- -D warnings", BACKEND),
        ("tsc --noEmit", "npx tsc --noEmit", FRONTEND),
    ]:
        p, d = sh(cmd, cwd)
        out.append({"id": f"STATIC-{len(out)+1:02d}", "name": name, "level": "Static", "result": "pass" if p.returncode == 0 else "fail",
                    "duration": round(d, 2), "detail": (p.stdout + p.stderr)[-600:] if p.returncode else ""})
    return out


def unit_tests():
    p2, _ = sh("cargo test --workspace 2>&1", BACKEND)
    cases = []
    for m in re.finditer(r"^test (\S+) \.\.\. (ok|FAILED|ignored)$", p2.stdout, re.M):
        cases.append({"id": f"UNIT-{len(cases)+1:03d}", "name": m.group(1), "level": "Unit",
                      "result": "pass" if m.group(2) == "ok" else ("skip" if m.group(2) == "ignored" else "fail"), "duration": 0})
    if p2.returncode != 0 and not any(c["result"] == "fail" for c in cases):
        cases.append({"id": "UNIT-BUILD", "name": "cargo test build", "level": "Unit", "result": "fail", "duration": 0, "detail": p2.stdout[-800:]})
    return cases


def reset_db():
    sh('psql -h localhost -U postgres -c "DROP DATABASE IF EXISTS ubgm_test WITH (FORCE)" -c "CREATE DATABASE ubgm_test"', check=True)


def start_api():
    sh("cargo build -q -p server", BACKEND, check=True)
    env = dict(os.environ, DATABASE_URL=DB, APP_ENV="dev", BIND="127.0.0.1:8080", RUST_LOG="warn", RATE_LIMIT_PER_MIN="1000000")
    log = open("/tmp/api.log", "w")
    proc = subprocess.Popen([str(BACKEND / "target/debug/server")], cwd=BACKEND, env=env, stdout=log, stderr=log, preexec_fn=os.setsid)
    for _ in range(120):
        try:
            import httpx
            if httpx.get("http://127.0.0.1:8080/api/v1/health", timeout=1).status_code == 200:
                return proc
        except Exception:
            pass
        time.sleep(0.5)
    raise SystemExit("API did not start: " + open("/tmp/api.log").read()[-2000:])


def stop(proc):
    if proc and proc.poll() is None:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
        proc.wait(timeout=20)


def api_tests(current):
    xml = "/tmp/junit.xml"
    p, d = sh(f"python3 -m pytest -q tests/api --junitxml={xml} -p no:cacheprovider", ROOT, env=dict(os.environ, API="http://127.0.0.1:8080/api/v1"))
    cases = []
    tree = ET.parse(xml)
    for tc in tree.iter("testcase"):
        mod = tc.get("classname", "").split(".")[-1]
        m = re.search(r"test_(t\d\d)", mod)
        task = m.group(1).upper() if m else "T??"
        failed = tc.find("failure") is not None or tc.find("error") is not None
        skipped = tc.find("skipped") is not None
        level = "Integration" if task == current else "Regression"
        detail = ""
        if failed:
            el = tc.find("failure") if tc.find("failure") is not None else tc.find("error")
            detail = (el.get("message") or "")[:400]
        cases.append({"id": f"{task}-API-{len([c for c in cases if c['id'].startswith(task)])+1:02d}", "name": tc.get("name"),
                      "level": level, "task": task, "result": "fail" if failed else ("skip" if skipped else "pass"),
                      "duration": round(float(tc.get("time", 0)), 3), "detail": detail})
    return cases


def start_web():
    p, d = sh("npm run build", FRONTEND)
    if p.returncode != 0:
        print(p.stdout[-3000:], p.stderr[-3000:])
        raise SystemExit("next build failed")
    log = open("/tmp/web.log", "w")
    proc = subprocess.Popen("npx next start -p 3000 -H 127.0.0.1", cwd=FRONTEND, shell=True, stdout=log, stderr=log, preexec_fn=os.setsid)
    import httpx
    for _ in range(120):
        try:
            if httpx.get("http://127.0.0.1:3000/", timeout=2).status_code == 200:
                return proc, round(d, 1)
        except Exception:
            pass
        time.sleep(0.5)
    raise SystemExit("web did not start")


def e2e_tests(current, shots_dir):
    shots_dir.mkdir(parents=True, exist_ok=True)
    p, d = sh(f"python3 tests/e2e/journeys.py {current} {shots_dir}", ROOT, timeout=1800)
    try:
        data = json.loads(p.stdout.strip().splitlines()[-1])
    except Exception:
        print(p.stdout[-3000:], p.stderr[-3000:])
        data = [{"id": "E2E-HARNESS", "name": "e2e harness", "level": "E2E", "result": "fail", "duration": 0, "detail": p.stderr[-500:], "shots": []}]
    for c in data:
        c["level"] = "E2E" if c.get("task") == current else "E2E regression"
    return data


def main():
    task, title = sys.argv[1], sys.argv[2]
    scope = sys.argv[3] if len(sys.argv) > 3 else ""
    started = datetime.now(IST)
    RESULTS.mkdir(parents=True, exist_ok=True)
    shots = RESULTS / "shots" / task
    if shots.exists():
        shutil.rmtree(shots)
    cases = static_checks()
    cases += unit_tests()
    reset_db()
    api = start_api()
    web = None
    try:
        cases += api_tests(task)
        # UI journeys get a clean database so screenshots show realistic data only.
        stop(api)
        reset_db()
        api = start_api()
        web, build_s = start_web()
        cases += e2e_tests(task, shots)
    finally:
        stop(web)
        stop(api)
    summary = {}
    for c in cases:
        s = summary.setdefault(c["level"], {"pass": 0, "fail": 0, "skip": 0})
        s[c["result"]] += 1
    res = {"task": task, "title": title, "scope": scope, "started": started.isoformat(), "finished": datetime.now(IST).isoformat(),
           "cases": cases, "summary": summary, "passed": all(c["result"] != "fail" for c in cases)}
    (RESULTS / f"{task}.json").write_text(json.dumps(res, indent=1))
    print(json.dumps({"task": task, "passed": res["passed"], "summary": summary}))
    for c in cases:
        if c["result"] == "fail":
            print("FAIL", c["id"], c["name"], c.get("detail", "")[:500])


if __name__ == "__main__":
    main()
