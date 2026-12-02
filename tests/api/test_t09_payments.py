import hashlib, hmac, json, uuid
import httpx
from conftest import API, admin, agreed_deal

EV = {"description": "Reel 1 and reel 2 published with #ad; 3 stories posted", "url": "https://instagram.com/p/abc123"}


def test_fund_submit_approve_release_full_flow():
    b, c, deal, mid = agreed_deal(2_200_000)
    v = b.post(f"/milestones/{mid}/fund").json()
    assert v["status"] == "funded" and v["milestones"][0]["status"] == "funded"
    m = b.get(f"/milestones/{mid}/money").json()
    assert (m["base"], m["platform_fee"], m["gst"], m["total_charged"]) == (2_200_000, 220_000, 39_600, 2_459_600)
    assert m["funded"] == 2_459_600 and m["held"] == 2_459_600 and m["released_to_provider"] == 0
    v = c.post(f"/milestones/{mid}/evidence", EV).json()
    assert v["status"] == "in_progress" and v["milestones"][0]["status"] == "submitted" and v["milestones"][0]["review_deadline"]
    v = b.post(f"/milestones/{mid}/approve").json()
    assert v["milestones"][0]["status"] == "released" and v["status"] == "completed"
    m = c.get(f"/milestones/{mid}/money").json()
    assert m["held"] == 0 and m["released_to_provider"] == 2_200_000 and m["fees_earned"] == 220_000 and m["gst_collected"] == 39_600 and m["refunded_to_owner"] == 0


def test_role_and_order_guards():
    b, c, deal, mid = agreed_deal()
    assert c.post(f"/milestones/{mid}/fund").status_code == 403           # provider cannot fund
    assert c.post(f"/milestones/{mid}/evidence", EV).status_code == 409   # not funded yet
    b.post(f"/milestones/{mid}/fund")
    assert b.post(f"/milestones/{mid}/fund").status_code == 409           # no double funding
    assert b.post(f"/milestones/{mid}/evidence", EV).status_code == 403   # owner cannot submit
    assert b.post(f"/milestones/{mid}/approve").status_code == 409        # nothing submitted yet
    c.post(f"/milestones/{mid}/evidence", EV)
    assert c.post(f"/milestones/{mid}/approve").status_code == 403       # provider cannot approve


def test_evidence_validation_and_duplicate_detection():
    b, c, deal, mid = agreed_deal()
    b.post(f"/milestones/{mid}/fund")
    assert c.post(f"/milestones/{mid}/evidence", {"description": "done"}).status_code == 422
    assert c.post(f"/milestones/{mid}/evidence", {"description": "Delivered both reels", "url": "http://x"}).status_code == 422
    c.post(f"/milestones/{mid}/evidence", EV)
    # second milestone in same deal: re-using the same evidence is rejected
    o = c.post(f"/deals/{deal}/offers", {"amount": 500_000, "scope": "One extra festival reel", "due_on": "2030-01-01"}).json()["offers"][-1]
    v = b.post(f"/offers/{o['id']}/accept", {"deliverables": "One extra festival reel"}).json()
    m2 = v["milestones"][1]["id"]
    b.post(f"/milestones/{m2}/fund")
    r = c.post(f"/milestones/{m2}/evidence", EV)
    assert r.status_code == 422 and "already submitted" in r.json()["error"]["message"]


def test_ledger_trial_balance_always_balanced():
    for _ in range(2):
        b, c, deal, mid = agreed_deal(1_234_567)
        b.post(f"/milestones/{mid}/fund"); c.post(f"/milestones/{mid}/evidence", dict(EV, url=f"https://x.com/{uuid.uuid4().hex}")); b.post(f"/milestones/{mid}/approve")
    l = admin().get("/admin/ledger").json()
    assert l["trial_balance"]["balanced"] and l["trial_balance"]["debits"] > 0
    t = l["totals"]
    assert t["partner_clearing"] == t["held_in_escrow"] + t["payable_to_providers"] + t["refunds_due"] + t["platform_fees"] + t["gst_payable"]


def test_ledger_requires_admin_and_money_requires_party():
    b, c, deal, mid = agreed_deal()
    assert b.get("/admin/ledger").status_code == 403
    from conftest import with_role
    assert with_role("business").get(f"/milestones/{mid}/money").status_code == 404


def _sign(body: bytes, secret="dev-webhook"):
    return hmac.new(secret.encode(), body, hashlib.sha256).hexdigest()


def test_webhook_signature_and_deduplication():
    body = json.dumps({"id": "evt_" + uuid.uuid4().hex, "type": "payment.captured"}).encode()
    assert httpx.post(API + "/webhooks/payments", content=body, headers={"x-signature": "00" * 32}).status_code == 401
    assert httpx.post(API + "/webhooks/payments", content=body).status_code == 401
    r1 = httpx.post(API + "/webhooks/payments", content=body, headers={"x-signature": _sign(body)})
    r2 = httpx.post(API + "/webhooks/payments", content=body, headers={"x-signature": _sign(body)})
    assert r1.json() == {"received": True, "duplicate": False} and r2.json()["duplicate"] is True
