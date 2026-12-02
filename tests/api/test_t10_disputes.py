import subprocess, uuid
from conftest import admin, agreed_deal

EV = {"description": "Reels published with #ad and stories posted", "url": None}
REASON = "Reel 2 is 12 seconds long; the agreed checklist says 30 to 45 seconds."


def submitted(amount=1_000_000):
    b, c, deal, mid = agreed_deal(amount)
    b.post(f"/milestones/{mid}/fund")
    c.post(f"/milestones/{mid}/evidence", dict(EV, url=f"https://instagram.com/p/{uuid.uuid4().hex[:8]}"))
    return b, c, deal, mid


def open_dispute(b, mid):
    return b.post(f"/milestones/{mid}/dispute", {"rule_ref": "quality_below_spec", "reason": REASON})


def find(mid):
    return next(x for x in admin().get("/admin/disputes").json()["items"] if x["milestone_id"] == mid)


def test_dispute_guards():
    b, c, deal, mid = submitted()
    assert c.post(f"/milestones/{mid}/dispute", {"rule_ref": "quality_below_spec", "reason": REASON}).status_code == 403
    assert b.post(f"/milestones/{mid}/dispute", {"rule_ref": "i_changed_my_mind", "reason": REASON}).status_code == 422
    assert b.post(f"/milestones/{mid}/dispute", {"rule_ref": "late_delivery", "reason": "bad"}).status_code == 422
    b2, c2, deal2, mid2 = agreed_deal()
    b2.post(f"/milestones/{mid2}/fund")
    assert open_dispute(b2, mid2).status_code == 409  # nothing submitted yet


def test_dispute_holds_funds_and_marks_deal():
    b, c, deal, mid = submitted()
    v = open_dispute(b, mid).json()
    assert v["status"] == "disputed" and v["milestones"][0]["status"] == "disputed"
    assert v["milestones"][0]["dispute"]["status"] == "open"
    assert b.post(f"/milestones/{mid}/approve").status_code == 409  # cannot approve while disputed
    assert b.get(f"/milestones/{mid}/money").json()["held"] == 1_118_000


def test_partial_decision_splits_money_and_completes_deal():
    b, c, deal, mid = submitted(1_000_000)
    open_dispute(b, mid)
    d = find(mid)
    assert d["rule"].startswith("Delivered work") and d["evidence"]
    a = admin()
    assert a.post(f"/admin/disputes/{d['id']}/decide", {"outcome": "partial", "release_bps": 10_000, "note": "Half the reels met spec"}).status_code == 422
    assert a.post(f"/admin/disputes/{d['id']}/decide", {"outcome": "partial", "release_bps": 5000, "note": "x"}).status_code == 422
    r = a.post(f"/admin/disputes/{d['id']}/decide", {"outcome": "partial", "release_bps": 6000, "note": "Reel 1 met spec, reel 2 did not."})
    assert r.status_code == 200 and r.json()["release_bps"] == 6000
    m = c.get(f"/milestones/{mid}/money").json()
    assert m["released_to_provider"] == 600_000 and m["fees_earned"] == 60_000 and m["gst_collected"] == 10_800
    assert m["refunded_to_owner"] == 1_118_000 - 600_000 - 60_000 - 10_800 and m["held"] == 0
    v = b.get(f"/deals/{deal}").json()
    assert v["status"] == "completed" and v["milestones"][0]["dispute"]["outcome"] == "partial"
    assert a.post(f"/admin/disputes/{d['id']}/decide", {"outcome": "refund", "note": "Changing my mind"}).status_code == 409
    assert a.get("/admin/ledger").json()["trial_balance"]["balanced"]


def test_refund_and_release_outcomes():
    b, c, deal, mid = submitted(500_000)
    open_dispute(b, mid)
    admin().post(f"/admin/disputes/{find(mid)['id']}/decide", {"outcome": "refund", "note": "Deliverables were not published."})
    m = b.get(f"/milestones/{mid}/money").json()
    assert m["refunded_to_owner"] == 559_000 and m["released_to_provider"] == 0
    assert b.get(f"/deals/{deal}").json()["milestones"][0]["status"] == "refunded"
    b2, c2, deal2, mid2 = submitted(500_000)
    open_dispute(b2, mid2)
    admin().post(f"/admin/disputes/{find(mid2)['id']}/decide", {"outcome": "release", "note": "Evidence matches the checklist."})
    assert c2.get(f"/milestones/{mid2}/money").json()["released_to_provider"] == 500_000


def test_rework_returns_to_funded_and_allows_resubmission():
    b, c, deal, mid = submitted()
    open_dispute(b, mid)
    admin().post(f"/admin/disputes/{find(mid)['id']}/decide", {"outcome": "rework", "note": "Re-shoot reel 2 at 30 seconds."})
    v = b.get(f"/deals/{deal}").json()
    assert v["milestones"][0]["status"] == "funded" and v["status"] == "in_progress"
    assert c.post(f"/milestones/{mid}/evidence", {"description": "Reel 2 re-shot at 34 seconds and republished", "url": "https://instagram.com/p/redo1"}).status_code == 200
    assert b.post(f"/milestones/{mid}/approve").json()["status"] == "completed"


def test_review_window_expiry_auto_releases():
    b, c, deal, mid = submitted(300_000)
    subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-qc",
                    f"UPDATE milestone SET review_deadline = now() - interval '1 minute' WHERE id = '{mid}'"], check=True)
    assert open_dispute(b, mid).status_code == 409  # window closed: no dispute after deadline
    r = admin().post("/admin/jobs/review-expiry")
    assert r.status_code == 200 and r.json()["released"] >= 1
    assert c.get(f"/milestones/{mid}/money").json()["released_to_provider"] == 300_000
    assert b.get(f"/deals/{deal}").json()["status"] == "completed"
