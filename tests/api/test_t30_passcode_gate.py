"""T30: tester passcode gate redirects must stay on the public site (relative Location),
never the hosting proxy's internal address (the localhost:10000 bug seen on Render)."""
import os, signal, subprocess, time
from pathlib import Path
import httpx
import pytest

ROOT = Path(__file__).resolve().parents[2]
PORT = 3017
BASE = f"http://127.0.0.1:{PORT}"
PASS = "@admin"
pytestmark = pytest.mark.skipif(not (ROOT / "frontend/.next/BUILD_ID").exists(), reason="needs a production web build (runs in the release cycle)")


@pytest.fixture(scope="module")
def web():
    env = dict(os.environ, STAGING_PASSCODE=PASS, PORT=str(PORT))
    p = subprocess.Popen(["npx", "next", "start", "-p", str(PORT)], cwd=ROOT / "frontend", env=env,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, preexec_fn=os.setsid)
    for _ in range(60):
        try:
            httpx.get(BASE + "/access", timeout=2)
            break
        except Exception:
            time.sleep(0.5)
    yield
    os.killpg(p.pid, signal.SIGTERM)


# Pretend we are behind a proxy that forwards a public host while the app listens internally.
PROXY = {"host": "amplivoca-web-staging.onrender.com", "x-forwarded-proto": "https"}


def test_unauthenticated_page_redirects_relatively_to_access(web):
    r = httpx.get(BASE + "/deals?tab=x", headers=PROXY, follow_redirects=False)
    assert r.status_code == 307
    loc = r.headers["location"]
    assert loc.endswith("/access?next=%2Fdeals%3Ftab%3Dx") and "localhost" not in loc and ":10000" not in loc


def test_wrong_passcode_relative_redirect_with_error(web):
    r = httpx.post(BASE + "/api/access", data={"passcode": "nope", "next": "/"}, headers=PROXY, follow_redirects=False)
    assert r.status_code == 303 and r.headers["location"] == "/access?error=1&next=%2F"
    assert "av_access" not in r.headers.get("set-cookie", "")


def test_right_passcode_sets_secure_cookie_and_goes_back(web):
    r = httpx.post(BASE + "/api/access", data={"passcode": PASS, "next": "/deals"}, headers=PROXY, follow_redirects=False)
    assert r.status_code == 303 and r.headers["location"] == "/deals"
    ck = r.headers["set-cookie"]
    assert "av_access=" in ck and "HttpOnly" in ck and "Secure" in ck
    cookie = ck.split(";")[0].split("=", 1)[1]
    ok = httpx.get(BASE + "/", cookies={"av_access": cookie}, follow_redirects=False)
    assert ok.status_code == 200


def test_open_redirects_refused(web):
    for bad in ["//evil.example", "https://evil.example", "/\\evil.example"]:
        r = httpx.post(BASE + "/api/access", data={"passcode": PASS, "next": bad}, follow_redirects=False)
        assert r.headers["location"] == "/"
