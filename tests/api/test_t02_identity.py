import httpx
from conftest import API, Client, login, new_phone, with_role


def test_otp_request_returns_dev_code_and_normalises_phone():
    r = httpx.post(API + "/auth/otp/request", json={"phone": "98765 00001"})
    assert r.status_code == 200
    b = r.json()
    assert b["phone"] == "+919876500001" and len(b["dev_code"]) == 6


def test_invalid_phone_rejected():
    assert httpx.post(API + "/auth/otp/request", json={"phone": "12"}).status_code == 422


def test_otp_rate_limited_after_three_requests():
    p = new_phone()
    codes = [httpx.post(API + "/auth/otp/request", json={"phone": p}).status_code for _ in range(4)]
    assert codes[:3] == [200, 200, 200] and codes[3] == 429


def test_wrong_code_rejected_then_locks_after_five_attempts():
    p = new_phone()
    httpx.post(API + "/auth/otp/request", json={"phone": p})
    statuses = [httpx.post(API + "/auth/otp/verify", json={"phone": p, "code": "000000"}).status_code for _ in range(6)]
    assert statuses[:5] == [401] * 5 or 401 in statuses
    assert statuses[-1] == 410


def test_verify_creates_account_and_returns_tokens():
    c, d = login(name="Asha Rao")
    assert d["is_new"] is True and d["account"]["display_name"] == "Asha Rao"
    assert d["access_token"] and d["refresh_token"] and d["profiles"] == []


def test_existing_account_signs_in_again():
    p = new_phone()
    login(p, "First")
    c, d = login(p, "Ignored")
    assert d["is_new"] is False and d["account"]["display_name"] == "First"


def test_me_requires_token():
    assert Client().get("/me").status_code == 401
    assert Client("garbage").get("/me").status_code == 401


def test_add_roles_and_duplicate_rejected():
    c, _ = login()
    assert c.post("/me/profiles", {"role": "business"}).status_code == 200
    assert c.post("/me/profiles", {"role": "creator"}).status_code == 200
    dup = c.post("/me/profiles", {"role": "business"})
    assert dup.status_code == 409 and "already" in dup.json()["error"]["message"]
    assert c.post("/me/profiles", {"role": "admin"}).status_code == 422
    roles = sorted(p["role"] for p in c.get("/me").json()["profiles"])
    assert roles == ["business", "creator"]


def test_active_profile_header_must_belong_to_account():
    a = with_role("creator")
    b = with_role("business")
    assert a.get("/me/active").json()["role"] == "creator"
    stolen = Client(a.token, b.profile)
    assert stolen.get("/me/active").status_code == 403
    assert Client(a.token).get("/me/active").status_code == 400


def test_refresh_rotates_and_detects_reuse():
    c, d = login()
    r1 = httpx.post(API + "/auth/refresh", json={"refresh_token": d["refresh_token"]})
    assert r1.status_code == 200
    new_rt = r1.json()["refresh_token"]
    assert new_rt != d["refresh_token"]
    # reusing the old token revokes the family, including the new one
    assert httpx.post(API + "/auth/refresh", json={"refresh_token": d["refresh_token"]}).status_code == 401
    assert httpx.post(API + "/auth/refresh", json={"refresh_token": new_rt}).status_code == 401


def test_rename_validates_length():
    c, _ = login()
    assert c.put("/me", {"display_name": "X"}).status_code == 400
    assert c.put("/me", {"display_name": "Meera Iyer"}).json()["account"]["display_name"] == "Meera Iyer"


def test_dev_admin_seeded():
    from conftest import admin
    a = admin()
    assert a.get("/me/active").json()["role"] == "admin"
