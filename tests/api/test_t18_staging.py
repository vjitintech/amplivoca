"""Staging profile: runs a second API instance exactly as Render will (APP_ENV=staging, PORT, private admin phone)."""
import os, signal, subprocess, time, uuid
import httpx

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
BIN = os.path.join(ROOT, "backend/target/debug/server")
STRONG = "staging-secret-" + "x" * 24


def fresh_db():
    """A brand-new database, like the empty Supabase staging project."""
    for sql in ("DROP DATABASE IF EXISTS ubgm_staging_test WITH (FORCE)", "CREATE DATABASE ubgm_staging_test"):
        subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-qc", sql], check=True)
    return "postgres://postgres@localhost:5432/ubgm_staging_test"


def run(env_extra, port, db="postgres://postgres@localhost:5432/ubgm_test"):
    env = {k: v for k, v in os.environ.items() if k not in ("BIND", "ADMIN_PHONE")}
    env.update({"DATABASE_URL": db, "RUST_LOG": "error", "PORT": str(port)}, **env_extra)
    return subprocess.Popen([BIN], env=env, preexec_fn=os.setsid, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def wait(port):
    for _ in range(80):
        try:
            return httpx.get(f"http://127.0.0.1:{port}/api/v1/health", timeout=1)
        except Exception:
            time.sleep(0.25)
    raise AssertionError("staging API did not start")


def stop(p):
    os.killpg(os.getpgid(p.pid), signal.SIGTERM)


def test_staging_refuses_weak_secrets():
    p = run({"APP_ENV": "staging"}, 8091)
    out, _ = p.communicate(timeout=30)
    assert p.returncode != 0 and "JWT_SECRET must be set" in out


def test_unknown_env_refused():
    p = run({"APP_ENV": "qa", "JWT_SECRET": STRONG, "OTP_PEPPER": STRONG, "WEBHOOK_SECRET": STRONG}, 8092)
    out, _ = p.communicate(timeout=30)
    assert p.returncode != 0 and "APP_ENV must be" in out


def test_staging_profile_behaviour():
    admin_phone = "+9188" + str(uuid.uuid4().int)[:8]
    p = run({"APP_ENV": "staging", "JWT_SECRET": STRONG, "OTP_PEPPER": STRONG, "WEBHOOK_SECRET": STRONG,
             "ADMIN_PHONE": admin_phone, "ALLOWED_ORIGINS": "https://staging.amplivoca.com"}, 8093, fresh_db())
    try:
        assert wait(8093).status_code == 200  # binds 0.0.0.0:$PORT like Render
        api = "http://127.0.0.1:8093/api/v1"
        # testers still see the sign-in code on screen
        r = httpx.post(api + "/auth/otp/request", json={"phone": admin_phone}).json()
        assert len(r["dev_code"]) == 6
        d = httpx.post(api + "/auth/otp/verify", json={"phone": admin_phone, "code": r["dev_code"]}).json()
        assert any(x["role"] == "admin" for x in d["profiles"])  # private admin phone seeded
        # the well-known dev admin number is NOT an admin on a fresh staging database
        r = httpx.post(api + "/auth/otp/request", json={"phone": "+910000000001"}).json()
        d = httpx.post(api + "/auth/otp/verify", json={"phone": "+910000000001", "code": r["dev_code"]}).json()
        assert all(x["role"] != "admin" for x in d["profiles"])
        # CORS only for the configured staging origin
        ok = httpx.options(api + "/health", headers={"origin": "https://staging.amplivoca.com", "access-control-request-method": "GET"})
        bad = httpx.options(api + "/health", headers={"origin": "http://localhost:3000", "access-control-request-method": "GET"})
        assert ok.headers.get("access-control-allow-origin") == "https://staging.amplivoca.com"
        assert "access-control-allow-origin" not in bad.headers
    finally:
        stop(p)


def test_rls_enabled_on_every_table():
    out = subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-tAc",
                          "SELECT count(*) FILTER (WHERE NOT rowsecurity), count(*) FROM pg_tables WHERE schemaname = 'public'"],
                         capture_output=True, text=True, check=True).stdout.strip()
    off, total = map(int, out.split("|"))
    assert total >= 27 and off == 0
