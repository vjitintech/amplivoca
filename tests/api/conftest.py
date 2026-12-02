import os, uuid, httpx, pytest

API = os.environ.get("API", "http://127.0.0.1:8080/api/v1")


class Client:
    def __init__(self, token=None, profile=None):
        self.token, self.profile = token, profile

    def _h(self):
        h = {}
        if self.token:
            h["authorization"] = f"Bearer {self.token}"
        if self.profile:
            h["x-role-profile"] = self.profile
        return h

    def get(self, path, **kw):
        return httpx.get(API + path, headers=self._h(), timeout=15, **kw)

    def post(self, path, json=None, **kw):
        return httpx.post(API + path, json=json if json is not None else {}, headers=self._h(), timeout=15, **kw)

    def put(self, path, json=None):
        return httpx.put(API + path, json=json or {}, headers=self._h(), timeout=15)


def new_phone():
    return "+9198" + str(uuid.uuid4().int)[:8]


def login(phone=None, name="Test User"):
    phone = phone or new_phone()
    r = httpx.post(API + "/auth/otp/request", json={"phone": phone}, timeout=15)
    assert r.status_code == 200, r.text
    code = r.json()["dev_code"]
    r = httpx.post(API + "/auth/otp/verify", json={"phone": phone, "code": code, "display_name": name}, timeout=15)
    assert r.status_code == 200, r.text
    d = r.json()
    return Client(d["access_token"]), d


def with_role(role, name="Test User", phone=None):
    c, d = login(phone, name)
    r = c.post("/me/profiles", {"role": role})
    assert r.status_code in (200, 201), r.text
    c.profile = r.json()["id"]
    return c


_ADMIN = None


def admin():
    """Seeded admin account (dev only): phone +910000000001. Signed in once per test session,
    because the OTP endpoint is (correctly) rate-limited per phone."""
    global _ADMIN
    if _ADMIN is None:
        c, d = login("+910000000001", "Platform Admin")
        prof = next(p for p in d["profiles"] if p["role"] == "admin")
        c.profile = prof["id"]
        _ADMIN = c
    return _ADMIN


@pytest.fixture
def anon():
    return Client()
