"""T32: GST tax invoices for the platform fee, payout statements, and monthly spend/earnings reports (JSON + CSV)."""
import random, re, string, uuid
import httpx
from conftest import API, BRIEF, ORG, admin, approve_profile, future, make_creator, with_role
from test_t10_disputes import find, open_dispute, submitted
from test_t28_on_platform import completed_deal

NUM = re.compile(r"^AMP/\d{2}-\d{2}/\d{5}$")


def deal_with_gstin(state="27", amount=2_000_000):
    pan = "".join(random.choices(string.ascii_uppercase, k=5)) + f"{random.randint(1000, 9999)}" + random.choice(string.ascii_uppercase)
    b = with_role("business", "Mumbai Brand")
    r = b.post("/organisations", dict(ORG, legal_name="Mumbai Snacks Pvt Ltd", pan=pan, gstin=f"{state}{pan}1Z5"))
    assert r.status_code == 200, r.text
    approve_profile(b.profile)
    c = make_creator("GST Creator " + uuid.uuid4().hex[:4], "Food", ["food"], "Mumbai", ["instagram"])
    brief = b.post("/briefs", BRIEF).json()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    deal = c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).json()["deal_id"]
    o = c.post(f"/deals/{deal}/offers", {"amount": amount, "scope": "2 Instagram reels + 3 stories", "due_on": future()}).json()["offers"][0]
    mid = b.post(f"/offers/{o['id']}/accept", {"deliverables": "2 reels with #ad", "review_days": 5}).json()["milestones"][0]["id"]
    b.post(f"/milestones/{mid}/fund")
    c.post(f"/milestones/{mid}/evidence", {"description": "Reels published with #ad and stories posted", "url": None})
    b.post(f"/milestones/{mid}/approve")
    return b, c, deal


def test_release_issues_tax_invoice_to_brand_and_statement_to_creator():
    b, c, deal = completed_deal(amount=2_000_000)
    items = b.get("/invoices").json()["items"]
    assert len(items) == 1
    i = items[0]
    assert i["kind"] == "tax_invoice" and NUM.match(i["number"]) and i["deal_id"] == deal
    # 10% fee on ₹20,000 = ₹2,000; GST 18% = ₹360, split CGST/SGST (no GSTIN → supplier state)
    assert (i["taxable"], i["cgst"], i["sgst"], i["igst"], i["total"], i["work_value"]) == (200_000, 18_000, 18_000, 0, 236_000, 2_000_000)
    full = b.get(f"/invoices/{i['id']}").json()
    assert full["sac"] == "998599" and full["total_in_words"] == "Rupees Two Thousand Three Hundred Sixty Only"
    assert full["specimen"] is True and full["supplier"]["state"].startswith("36-Telangana")
    assert full["place_of_supply"].startswith("36-")
    s = c.get("/invoices").json()["items"]
    assert len(s) == 1 and s[0]["kind"] == "payout_statement" and s[0]["number"].startswith("AMPPS/") and s[0]["work_value"] == 2_000_000


def test_interstate_buyer_gets_igst_and_gstin_on_invoice():
    b, _, _ = deal_with_gstin("27")
    i = b.get("/invoices").json()["items"][0]
    assert (i["cgst"], i["sgst"], i["igst"]) == (0, 0, 36_000)
    full = b.get(f"/invoices/{i['id']}").json()
    assert full["party_gstin"].startswith("27") and full["place_of_supply"] == "27-Maharashtra"
    assert full["party_name"] == "Mumbai Snacks Pvt Ltd"


def test_numbers_are_unique_and_sequential():
    nums = []
    for _ in range(2):
        b, _, _ = completed_deal(amount=1_000_000)
        nums.append(b.get("/invoices").json()["items"][0]["number"])
    a, z = int(nums[0][-5:]), int(nums[1][-5:])
    assert z > a and nums[0] != nums[1]


def test_partial_dispute_invoices_only_the_released_share_and_full_refund_none():
    b, c, deal, mid = submitted(1_000_000)
    open_dispute(b, mid)
    admin().post(f"/admin/disputes/{find(mid)['id']}/decide", {"outcome": "partial", "release_bps": 6000, "note": "Reel 1 met spec, reel 2 did not."})
    i = b.get("/invoices").json()["items"][0]
    assert i["work_value"] == 600_000 and i["taxable"] == 60_000 and i["cgst"] + i["sgst"] == 10_800
    assert c.get("/invoices").json()["items"][0]["work_value"] == 600_000
    b2, c2, _, mid2 = submitted(500_000)
    open_dispute(b2, mid2)
    admin().post(f"/admin/disputes/{find(mid2)['id']}/decide", {"outcome": "refund", "note": "Deliverables were not published."})
    assert b2.get("/invoices").json()["items"] == [] and c2.get("/invoices").json()["items"] == []


def test_spend_and_earnings_reports_json_and_csv():
    b, c, _ = completed_deal(amount=2_000_000)
    r = b.get("/reports/money").json()
    assert r["view"] == "spend" and r["totals"] == {"count": 1, "work_value": 2_000_000, "platform_fee": 200_000, "cgst_sgst": 36_000, "igst": 0, "total": 2_236_000}
    assert len(r["months"]) == 1
    csv = b.get("/reports/money?format=csv")
    assert csv.status_code == 200 and csv.headers["content-type"].startswith("text/csv")
    assert "attachment" in csv.headers["content-disposition"] and "amplivoca-spend-" in csv.headers["content-disposition"]
    lines = csv.text.strip().splitlines()
    assert lines[0].startswith("Month,Payments") and lines[-1] == "Total,1,20000.00,2000.00,360.00,0.00,22360.00"
    e = c.get("/reports/money").json()
    assert e["view"] == "earnings" and e["totals"]["work_value"] == 2_000_000
    assert c.get("/reports/money?format=csv").text.strip().splitlines()[-1] == "Total,1,20000.00"
    assert b.get("/reports/money?from=2026-13").status_code == 422
    assert b.get("/reports/money?from=2026-11&to=2026-10").status_code == 422
    assert b.get("/reports/money?from=2020-01&to=2020-02").json()["totals"]["count"] == 0


def test_invoices_are_private():
    b, c, _ = completed_deal()
    iid = b.get("/invoices").json()["items"][0]["id"]
    assert c.get(f"/invoices/{iid}").status_code == 404
    assert with_role("business").get(f"/invoices/{iid}").status_code == 404
    assert admin().get(f"/invoices/{iid}").status_code == 200
    assert httpx.get(API + "/invoices").status_code == 401
