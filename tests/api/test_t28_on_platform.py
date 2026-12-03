"""T28: contact details hidden until the first payment is held; one-click rehire at a lower fee."""
from conftest import agreed_deal, future, make_deal, with_role
from test_t09_payments import EV


def completed_deal(amount=2_000_000):
    b, c, deal, mid = agreed_deal(amount=amount)
    b.post(f"/milestones/{mid}/fund")
    c.post(f"/milestones/{mid}/evidence", EV)
    b.post(f"/milestones/{mid}/approve")
    assert b.get(f"/deals/{deal}").json()["status"] == "completed"
    return b, c, deal


def test_contacts_hidden_before_funding_and_shown_after():
    b, c, deal, mid = agreed_deal()
    r = c.post(f"/deals/{deal}/messages", {"body": "WhatsApp me on 98765 43210 or kiran@gmail.com, I post as @kiran_reviews"}).json()
    assert r["contact_hidden"] is True
    assert "98765" not in r["body"] and "gmail" not in r["body"] and "@kiran_reviews" in r["body"]
    stored = b.get(f"/deals/{deal}/messages").json()["items"][-1]["body"]
    assert "98765" not in stored  # never stored
    ok = c.post(f"/deals/{deal}/messages", {"body": "Reels due on 15/12, budget ₹18,000"}).json()
    assert ok["contact_hidden"] is False and ok["body"] == "Reels due on 15/12, budget ₹18,000"
    b.post(f"/milestones/{mid}/fund")
    after = c.post(f"/deals/{deal}/messages", {"body": "Courier to 98765 43210 please"}).json()
    assert after["contact_hidden"] is False and "98765 43210" in after["body"]


def test_rehire_after_completion_lower_fee_charged():
    b, c, deal = completed_deal()
    r = b.post(f"/deals/{deal}/rehire").json()
    new = r["deal_id"]
    assert r["fee_bps"] == 800 and r["existing"] is False
    d = b.get(f"/deals/{new}").json()
    assert d["fee_bps"] == 800 and d["rehire_of"] == deal and d["title"].endswith("(repeat)") and d["status"] == "negotiating"
    assert c.get(f"/deals/{new}").json()["you"] == "provider"
    assert b.post(f"/deals/{deal}/rehire").json() == {"deal_id": new, "fee_bps": 800, "existing": True}
    o = c.post(f"/deals/{new}/offers", {"amount": 1_000_000, "scope": "1 reel with Telugu voiceover", "due_on": future()}).json()["offers"][0]
    mid = b.post(f"/offers/{o['id']}/accept", {"deliverables": "1 reel with #ad", "review_days": 5}).json()["milestones"][0]["id"]
    b.post(f"/milestones/{mid}/fund")
    m = b.get(f"/milestones/{mid}/money").json()
    assert (m["platform_fee"], m["gst"], m["total_charged"]) == (80_000, 14_400, 1_094_400)
    assert any(x["id"] == new for x in b.get("/deals/mine").json()["items"])


def test_rehire_rules():
    b, c, deal, _ = agreed_deal()
    r = b.post(f"/deals/{deal}/rehire")
    assert r.status_code == 409 and "completed" in r.json()["error"]["message"]
    assert c.post(f"/deals/{deal}/rehire").status_code == 403
    assert with_role("business").post(f"/deals/{deal}/rehire").status_code in (403, 404)
    _, _, d2 = make_deal()
    assert b.post(f"/deals/{d2}/rehire").status_code in (403, 404)
