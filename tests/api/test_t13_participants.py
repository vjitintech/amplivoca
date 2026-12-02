import uuid
from conftest import FEEDBACK, admin, approved_business, campaign_body, make_lead, participant, recruiting_campaign, with_role


def fb(evidence=None):
    return dict(FEEDBACK, evidence=evidence or f"Lesson complete screenshot {uuid.uuid4().hex[:6]}")


def test_pool_needs_agreed_lead_terms_and_correct_amount():
    b = approved_business()
    c = b.post("/campaigns", campaign_body(target_participants=4, incentive_per_participant=20_000)).json()
    b.post(f"/campaigns/{c['id']}/publish")
    l = make_lead()
    l.post(f"/campaigns/{c['id']}/applications", {"plan": "Recruit via college clubs and verify each screenshot personally.", "proposed_fee": 1_500_000})
    app = b.get(f"/campaigns/{c['id']}/applications").json()["items"][0]
    b.post(f"/applications/{app['id']}/select")
    r = b.post(f"/campaigns/{c['id']}/fund-incentives")
    assert r.status_code == 409 and "Deal Room" in r.json()["error"]["message"]
    b2, l2, cid = recruiting_campaign(target=4, incentive=20_000)
    led = admin().get("/admin/ledger").json()
    escrow = next(a for a in led["accounts"] if a["code"] == f"escrow:campaign:{cid}")
    assert escrow["credit"] == 4 * (20_000 + 2_000 + 360)


def test_full_participant_flow_pays_incentive():
    b, l, cid = recruiting_campaign()
    p = participant()
    task = next(t for t in p.get("/tasks").json()["items"] if t["campaign_id"] == cid)
    assert task["incentive"] == 20_000 and task["participation"] is None and task["spots_left"] == 4
    r = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex})
    pid = r.json()["id"]
    assert r.json()["status"] == "enrolled"
    assert p.post(f"/participations/{pid}/submit", fb()).status_code == 409  # consent first
    assert p.post(f"/participations/{pid}/consent").json()["status"] == "consented"
    assert p.post(f"/participations/{pid}/submit", dict(fb(), rating=9)).status_code == 422
    assert p.post(f"/participations/{pid}/submit", fb()).json()["status"] == "submitted"
    assert b.get(f"/campaigns/{cid}").json()["status"] == "live"
    rows = l.get(f"/campaigns/{cid}/participations").json()["items"]
    assert rows[0]["answers"]["what_to_improve"].startswith("OTP") and "phone" not in rows[0]
    v = l.post(f"/participations/{pid}/verify", {"approve": True}).json()
    assert v["status"] == "paid" and v["incentive_paid"] == 20_000
    assert admin().get("/admin/ledger").json()["trial_balance"]["balanced"]


def test_negative_feedback_is_paid_the_same():
    b, l, cid = recruiting_campaign()
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p.post(f"/participations/{pid}/consent")
    p.post(f"/participations/{pid}/submit", dict(fb(), rating=1, what_worked="Nothing much really"))
    assert l.post(f"/participations/{pid}/verify", {"approve": True}).json()["incentive_paid"] == 20_000


def test_duplicate_device_and_evidence_are_flagged():
    b, l, cid = recruiting_campaign()
    device = uuid.uuid4().hex
    p1, p2 = participant("A One"), participant("B Two")
    r1 = p1.post(f"/campaigns/{cid}/participations", {"device_fingerprint": device})
    r2 = p2.post(f"/campaigns/{cid}/participations", {"device_fingerprint": device})
    assert r1.json()["status"] == "enrolled" and r2.json()["status"] == "flagged" and r2.json()["flag"] == "device_already_used_in_campaign"
    assert p2.post(f"/participations/{r2.json()['id']}/consent").status_code == 409
    p3 = participant("C Three")
    pid1 = r1.json()["id"]
    pid3 = p3.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    for p, pid in [(p1, pid1), (p3, pid3)]:
        p.post(f"/participations/{pid}/consent")
    assert p1.post(f"/participations/{pid1}/submit", fb("same screenshot text")).json()["status"] == "submitted"
    r = p3.post(f"/participations/{pid3}/submit", fb("Same Screenshot Text"))
    assert r.json()["status"] == "flagged" and r.json()["flag"] == "duplicate_evidence"
    assert l.post(f"/participations/{pid3}/verify", {"approve": False}).status_code == 422
    assert l.post(f"/participations/{pid3}/verify", {"approve": False, "reason": "Copied evidence"}).json()["status"] == "rejected"


def test_capacity_duplicates_and_access():
    b, l, cid = recruiting_campaign(target=1)
    p = participant()
    assert p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": "d1"}).status_code == 200
    assert p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": "d1x"}).status_code == 409
    assert participant("Late").post(f"/campaigns/{cid}/participations", {"device_fingerprint": "d2"}).status_code == 409  # full
    assert with_role("participant").post(f"/campaigns/{cid}/participations", {"device_fingerprint": "d3"}).status_code == 403  # no adult profile
    assert make_lead("Other Lead").get(f"/campaigns/{cid}/participations").status_code == 404
