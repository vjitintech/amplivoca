import uuid
from conftest import admin, participant, recruiting_campaign

ANS = [(5, "Clear Telugu lessons and short videos", "OTP signup was slow"),
       (2, "Lessons okay", "OTP never arrived, signup failed twice"),
       (3, "Short lessons are nice", "Signup asks too many details; OTP slow")]


def run_campaign(target=5):
    b, l, cid = recruiting_campaign(target=target)
    pids = []
    for i, (rating, w, imp) in enumerate(ANS):
        p = participant(f"Person {i} Surname")
        pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
        p.post(f"/participations/{pid}/consent")
        p.post(f"/participations/{pid}/submit", {"rating": rating, "what_worked": w, "what_to_improve": imp, "evidence": f"shot {uuid.uuid4().hex}"})
        pids.append(pid)
    return b, l, cid, pids


def test_report_funnel_ratings_themes_and_critical_feedback():
    b, l, cid, pids = run_campaign()
    for pid in pids[:2]:
        l.post(f"/participations/{pid}/verify", {"approve": True})
    r = b.get(f"/campaigns/{cid}/report").json()
    assert r["funnel"] == {"target": 5, "joined": 3, "consented": 3, "submitted": 3, "verified_paid": 2, "flagged": 0, "rejected": 0, "withdrawn": 0}
    assert r["ratings"] == {"average": 3.3, "distribution": [0, 1, 1, 0, 1]}
    improve = {t["theme"]: t["mentions"] for t in r["themes"]["to_improve"]}
    assert improve["otp"] == 3 and improve["signup"] == 3
    assert {t["theme"] for t in r["themes"]["what_worked"]} >= {"lessons", "short"}
    assert len(r["critical_feedback"]) == 2  # ratings 2 and 3 preserved
    assert r["method"]["sample_size"] == 3 and "Small sample" in r["method"]["caution"]
    assert r["money"]["incentives_paid"] == 40_000 and r["money"]["pool_funded"] == 5 * 22_360


def test_report_access_owner_and_lead_only():
    b, l, cid, _ = run_campaign()
    assert l.get(f"/campaigns/{cid}/report").status_code == 200
    assert participant().get(f"/campaigns/{cid}/report").status_code == 404


def test_close_requires_pending_verifications_and_refunds_unused_pool():
    b, l, cid, pids = run_campaign(target=5)
    r = b.post(f"/campaigns/{cid}/close")
    assert r.status_code == 409 and "need verification" in r.json()["error"]["message"]
    for pid in pids:
        l.post(f"/participations/{pid}/verify", {"approve": True})
    r = b.post(f"/campaigns/{cid}/close").json()
    assert r["status"] == "closed" and r["refunded_unused_incentives"] == 2 * 22_360
    assert b.get(f"/campaigns/{cid}/report").json()["money"]["pool_remaining"] == 0
    assert admin().get("/admin/ledger").json()["trial_balance"]["balanced"]
    assert b.post(f"/campaigns/{cid}/close").status_code == 409


def test_withdrawal_frees_a_place_and_owner_sees_short_names():
    b, l, cid = recruiting_campaign(target=1)
    p = participant("Ravi Kumar")
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    assert l.get(f"/campaigns/{cid}/participations").json()["items"][0]["name"] == "Ravi K."
    p.post(f"/participations/{pid}/consent")
    assert p.post(f"/participations/{pid}/withdraw").json()["status"] == "withdrawn"
    assert participant("Next Person").post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).status_code == 200
    assert p.post(f"/participations/{pid}/withdraw").status_code == 409
