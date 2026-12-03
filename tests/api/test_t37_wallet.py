"""T37: prepaid wallet (simulated): top up, fund milestones and incentive pools from the balance, refunds, withdraw."""
from conftest import admin, agreed_deal, approved_business, campaign_body, make_lead, with_role
from test_t10_disputes import find, open_dispute, submitted


def test_top_up_limits_idempotency_and_history():
    b = approved_business()
    w = b.get("/wallet").json()
    assert w["balance"] == 0 and w["history"] == [] and w["simulated"] is True
    assert b.post("/wallet/top-up", {"amount": 10_000}).status_code == 422  # below ₹500
    assert b.post("/wallet/top-up", {"amount": 200_000_000}).status_code == 422
    w = b.post("/wallet/top-up", {"amount": 5_000_000, "request_id": "tap-1"}).json()
    assert w["balance"] == 5_000_000 and w["history"][0]["label"] == "Top-up" and w["history"][0]["amount"] == 5_000_000
    assert b.post("/wallet/top-up", {"amount": 5_000_000, "request_id": "tap-1"}).json()["balance"] == 5_000_000  # double tap
    assert with_role("creator").get("/wallet").status_code == 403


def test_fund_milestone_from_wallet_and_insufficient_balance():
    b, c, deal, mid = agreed_deal(amount=2_000_000)  # charged 2,236,000 with fee + GST
    b.post("/wallet/top-up", {"amount": 2_000_000})
    r = b.post(f"/milestones/{mid}/fund", {"source": "wallet"})
    assert r.status_code == 409 and "Top up" in r.json()["error"]["message"]
    assert b.post(f"/milestones/{mid}/fund", {"source": "bitcoin"}).status_code == 422
    b.post("/wallet/top-up", {"amount": 500_000})
    v = b.post(f"/milestones/{mid}/fund", {"source": "wallet"}).json()
    assert v["milestones"][0]["status"] == "funded"
    w = b.get("/wallet").json()
    assert w["balance"] == 2_500_000 - 2_236_000 and w["history"][0]["amount"] == -2_236_000
    assert "milestone" in w["history"][0]["label"]
    assert admin().get("/admin/ledger").json()["trial_balance"]["balanced"]


def test_fund_incentive_pool_from_wallet():
    b = approved_business()
    c = b.post("/campaigns", campaign_body(target_participants=4, incentive_per_participant=20_000)).json()
    b.post(f"/campaigns/{c['id']}/publish")
    l = make_lead()
    l.post(f"/campaigns/{c['id']}/applications", {"plan": "Recruit via college clubs and verify each screenshot personally.", "proposed_fee": 1_500_000})
    app = b.get(f"/campaigns/{c['id']}/applications").json()["items"][0]
    deal = b.post(f"/applications/{app['id']}/select").json()["deal_id"]
    offer = b.get(f"/deals/{deal}").json()["offers"][0]
    b.post(f"/offers/{offer['id']}/accept", {"deliverables": "Recruit and verify 4 participants"})
    b.post("/wallet/top-up", {"amount": 100_000})
    assert b.post(f"/campaigns/{c['id']}/fund-incentives", {"source": "wallet"}).status_code == 200
    w = b.get("/wallet").json()
    assert w["balance"] == 100_000 - 4 * (20_000 + 2_000 + 360) and w["history"][0]["label"] == "Funded a campaign incentive pool"


def test_refunds_move_into_wallet_and_withdraw():
    b, c, deal, mid = submitted(500_000)
    open_dispute(b, mid)
    admin().post(f"/admin/disputes/{find(mid)['id']}/decide", {"outcome": "refund", "note": "Deliverables were not published."})
    w = b.get("/wallet").json()
    assert w["refunds_due"] == 559_000 and w["balance"] == 0
    w = b.post("/wallet/claim-refunds").json()
    assert w["refunds_due"] == 0 and w["balance"] == 559_000 and w["history"][0]["label"] == "Refunds moved to wallet"
    assert b.post("/wallet/claim-refunds").status_code == 409
    assert b.post("/wallet/withdraw", {"amount": 600_000}).status_code == 409
    w = b.post("/wallet/withdraw", {"amount": 59_000}).json()
    assert w["balance"] == 500_000 and w["history"][0]["label"] == "Withdrawn to bank"
    assert admin().get("/admin/ledger").json()["trial_balance"]["balanced"]
