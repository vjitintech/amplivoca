from conftest import complete_checklist, admin, with_role

ORG = {"legal_name": "Endoxous International Pvt Ltd", "entity_type": "company", "cin": "U72900TG2020PTC123456",
       "pan": "abcde1234f", "gstin": "36ABCDE1234F1Z5"}


def business_with_org():
    b = with_role("business", "Vijay")
    r = b.post("/organisations", ORG)
    assert r.status_code == 200, r.text
    return b, r.json()


def find_case(a, profile_id, status="pending"):
    items = a.get(f"/admin/verifications?status={status}").json()["items"]
    return next(c for c in items if c["profile_id"] == profile_id)


def test_org_registration_validates_by_entity_type():
    b = with_role("business")
    r = b.post("/organisations", dict(ORG, cin=None))
    assert r.status_code == 422 and "CIN" in r.json()["error"]["message"]
    r = b.post("/organisations", dict(ORG, pan="BAD"))
    assert r.status_code == 422 and "PAN" in r.json()["error"]["message"]
    r = b.post("/organisations", dict(ORG, gstin="36ZZZZZ9999Z1Z5"))
    assert r.status_code == 422 and "same PAN" in r.json()["error"]["message"]


def test_org_registration_opens_pending_case_and_uppercases():
    b, body = business_with_org()
    assert body["organisation"]["pan"] == "ABCDE1234F"
    assert body["verification"]["status"] == "pending"


def test_only_business_can_register_org():
    c = with_role("creator")
    assert c.post("/organisations", ORG).status_code == 403


def test_admin_queue_requires_admin():
    b = with_role("business")
    assert b.get("/admin/verifications").status_code == 403


def test_admin_approves_and_profile_becomes_approved():
    b, _ = business_with_org()
    a = admin()
    case = find_case(a, b.profile)
    assert case["organisation"]["legal_name"] == ORG["legal_name"]
    complete_checklist(b.profile)  # T23: checklist must be reviewed first
    r = a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "approve"})
    assert r.status_code == 200 and r.json()["status"] == "approved"
    assert b.get("/me/active").json()["verification_status"] == "approved"
    # deciding again is an invalid transition
    assert a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "approve"}).status_code == 409


def test_reject_needs_reason_and_resubmission_reopens():
    b, _ = business_with_org()
    a = admin()
    case = find_case(a, b.profile)
    assert a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "needs_info"}).status_code == 422
    r = a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "needs_info", "reason": "Upload a clearer PAN copy"})
    assert r.json()["status"] == "needs_info"
    mine = b.get("/organisations/mine").json()
    assert mine["verification"] == {"status": "needs_info", "reason": "Upload a clearer PAN copy"}
    b.post("/organisations", ORG)  # resubmit
    assert b.get("/organisations/mine").json()["verification"]["status"] == "pending"


def test_creator_requests_review_only_with_profile():
    c = with_role("creator")
    assert c.post("/verification/request").status_code == 409
    c.put("/creators/me", {"bio": "Tech reviews", "tags": ["technology"]})
    assert c.post("/verification/request").status_code == 200
    a = admin()
    assert find_case(a, c.profile)["check_type"] == "creator_review"


def test_suspend_and_reinstate_require_reason():
    c = with_role("creator")
    c.put("/creators/me", {"bio": "x", "tags": []})
    c.post("/verification/request")
    a = admin()
    a.post(f"/admin/verifications/{find_case(a, c.profile)['id']}/decide", {"decision": "approve"})
    assert a.post(f"/admin/profiles/{c.profile}/suspend", {"reason": "no"}).status_code == 409
    assert a.post(f"/admin/profiles/{c.profile}/suspend", {"reason": "Fake follower pattern confirmed"}).json()["verification_status"] == "suspended"
    assert c.get("/me/active").status_code == 403  # suspended profile cannot act
    assert a.post(f"/admin/profiles/{c.profile}/suspend", {"reason": "Appeal upheld", "reinstate": True}).json()["verification_status"] == "approved"


def test_audit_chain_is_valid_and_grows():
    a = admin()
    before = a.get("/admin/audit/verify").json()
    business_with_org()
    after = a.get("/admin/audit/verify").json()
    assert before["valid"] and after["valid"] and after["events"] == before["events"] + 1


def test_audit_chain_detects_tampering():
    import subprocess
    a = admin()
    business_with_org()
    subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-qc",
                    "UPDATE audit_event SET detail = '{\"tampered\":true}' WHERE id = (SELECT min(id) FROM audit_event)"], check=True)
    r = a.get("/admin/audit/verify").json()
    assert r["valid"] is False
    subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-qc", "TRUNCATE audit_event"], check=True)
    assert a.get("/admin/audit/verify").json()["valid"] is True
