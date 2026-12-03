"""T26: one results view per brand combining creator deals (Amplify) and customer campaigns (Pulse)."""
from conftest import agreed_deal, with_role
from test_t14_report import run_campaign


def test_amplify_rows_totals_and_best_creators():
    b, c, deal, _ = agreed_deal(amount=2_000_000)
    b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example"})
    b.post(f"/deals/{deal}/sales", {"orders": 40, "revenue": 6_000_000})
    r = b.get("/results/overview").json()
    row = next(x for x in r["amplify"] if x["deal_id"] == deal)
    assert row["cost"] == 2_000_000 and row["orders"] == 40 and row["cost_per_order"] == 50_000
    t = r["totals"]
    assert t["amplify_spend"] == 2_000_000 and t["revenue"] == 6_000_000 and t["return_on_spend"] == 3.0
    assert r["best_creators"][0]["deal_id"] == deal


def test_pulse_rows_responses_rating_and_cost_per_response():
    b, l, cid, pids = run_campaign()
    for pid in pids[:2]:
        l.post(f"/participations/{pid}/verify", {"approve": True})
    r = b.get("/results/overview").json()
    row = next(x for x in r["pulse"] if x["campaign_id"] == cid)
    assert row["responses"] == 3 and row["verified"] == 2 and row["average_rating"] == 3.3
    assert row["cost"] == 40_000 and row["cost_per_response"] == 40_000 // 3
    assert r["totals"]["responses"] == 3 and r["totals"]["average_rating"] == 3.3


def test_empty_for_new_brand_and_business_only():
    b = with_role("business")
    r = b.get("/results/overview").json()
    assert r["amplify"] == [] and r["pulse"] == [] and r["totals"]["cost_per_order"] is None
    assert with_role("creator").get("/results/overview").status_code == 403
