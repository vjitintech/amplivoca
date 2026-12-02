import concurrent.futures as cf, os, signal, statistics, subprocess, time, uuid
import httpx
from conftest import API, ORG, admin, agreed_deal, approved_business, with_role

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def test_security_headers_and_request_id():
    r = httpx.get(API + "/health")
    h = r.headers
    assert h["server-timing"].startswith("app;dur=")
    assert h["strict-transport-security"].startswith("max-age=31536000")
    assert h["x-frame-options"] == "DENY" and "frame-ancestors 'none'" in h["content-security-policy"]
    assert h["permissions-policy"].startswith("camera=()") and h["x-content-type-options"] == "nosniff"
    assert len(h["x-request-id"]) >= 32
    assert httpx.get(API + "/health", headers={"x-request-id": "trace-abc-123"}).headers["x-request-id"] == "trace-abc-123"


def test_oversized_body_rejected():
    r = httpx.post(API + "/auth/otp/request", content=b"{\"phone\":\"" + b"9" * (2 * 1024 * 1024) + b"\"}", headers={"content-type": "application/json"})
    assert r.status_code == 413


def test_rate_limit_on_dedicated_instance():
    env = dict(os.environ, DATABASE_URL="postgres://postgres@localhost:5432/ubgm_test", BIND="127.0.0.1:8090", RATE_LIMIT_PER_MIN="5", RUST_LOG="error")
    proc = subprocess.Popen([os.path.join(ROOT, "backend/target/debug/server")], env=env, preexec_fn=os.setsid, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(60):
            try:
                httpx.get("http://127.0.0.1:8090/api/v1/health", headers={"x-forwarded-for": "warmup"}, timeout=1)
                break
            except Exception:
                time.sleep(0.25)
        codes = [httpx.get("http://127.0.0.1:8090/api/v1/health", headers={"x-forwarded-for": "203.0.113.7"}).status_code for _ in range(7)]
        assert codes[:5] == [200] * 5 and codes[5:] == [429, 429]
        r = httpx.get("http://127.0.0.1:8090/api/v1/health", headers={"x-forwarded-for": "203.0.113.7"})
        assert r.headers["retry-after"] == "60"
        assert httpx.get("http://127.0.0.1:8090/api/v1/health", headers={"x-forwarded-for": "198.51.100.9"}).status_code == 200
    finally:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)


def test_duplicate_pan_flagged_for_admin():
    pan = "QWERT" + str(uuid.uuid4().int)[:4] + "Z"
    a1, a2 = with_role("business"), with_role("business")
    for b in (a1, a2):
        assert b.post("/organisations", dict(ORG, pan=pan)).status_code == 200
    items = admin().get("/admin/verifications").json()["items"]
    mine = [i for i in items if i["profile_id"] in (a1.profile, a2.profile)]
    assert all(i["risk_flags"] == ["PAN also used by 1 other organisation(s)"] for i in mine)


def p95(samples):
    return statistics.quantiles(samples, n=20)[18] * 1000


def timed(fn):
    """Server-side latency from the Server-Timing header (excludes Python client queuing)."""
    r = fn()
    assert r.status_code < 300, r.text
    return float(r.headers["server-timing"].split("dur=")[1]) / 1000


def test_read_latency_p95_under_120ms():
    b = approved_business()
    h = {"authorization": f"Bearer {b.token}", "x-role-profile": b.profile}
    with httpx.Client(headers=h) as c, cf.ThreadPoolExecutor(20) as ex:
        calls = [lambda: c.get(API + "/creators?limit=30"), lambda: c.get(API + "/dashboard"), lambda: c.get(API + "/health")] * 100
        lat = list(ex.map(lambda f: timed(f), calls))
    assert p95(lat) < 120, f"p95 {p95(lat):.1f} ms"


def test_write_latency_p95_under_250ms():
    b, c, deal, mid = agreed_deal()
    h = {"authorization": f"Bearer {b.token}", "x-role-profile": b.profile}
    with httpx.Client(headers=h) as cl, cf.ThreadPoolExecutor(10) as ex:
        lat = list(ex.map(lambda i: timed(lambda: cl.post(API + f"/deals/{deal}/messages", json={"body": f"load message {i}"})), range(150)))
    assert p95(lat) < 250, f"p95 {p95(lat):.1f} ms"
    assert len(b.get(f"/deals/{deal}/messages").json()["items"]) == 150
