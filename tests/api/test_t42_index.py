"""T42: Amplivoca India Index — anonymised benchmarks published only with enough deals and brands."""
import httpx
from conftest import API, with_role
from test_t28_on_platform import completed_deal


def cells(d):
    yield from (b["deal_value"] for b in d["creators"]["deal_value_by_band"])
    yield d["results"]["cost_per_order"]
    yield d["results"]["cost_per_click"]
    yield d["customers"]["cost_per_verified_customer"]
    yield d["customers"]["awareness_lift_pts"]
    yield from (k["cost_per_verified"] for k in d["customers"]["by_campaign_type"])


def test_index_publishes_quartiles_once_enough_brands_and_hides_small_cells():
    brands = []
    for i in range(5):
        b, c, deal = completed_deal(amount=1_000_000 + i * 100_000)
        b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example"})
        b.post(f"/deals/{deal}/sales", {"orders": 10, "revenue": 500_000})
        brands.append(b)
    d = with_role("creator").get("/benchmarks").json()
    assert d["title"].startswith("Amplivoca India Index — ")
    micro = next(x for x in d["creators"]["deal_value_by_band"] if x["band"] == "micro")["deal_value"]
    assert micro is not None and micro["n"] >= 5 and micro["p25"] <= micro["median"] <= micro["p75"]
    cpo = d["results"]["cost_per_order"]
    assert cpo is not None and cpo["n"] >= 5
    assert all(c is None or c["n"] >= 5 for c in cells(d))  # nothing below the threshold is shown
    assert "at least 5" in d["method"] and "3 different brands" in d["method"]
    assert httpx.get(API + "/benchmarks").status_code == 401
    mine = brands[0].get("/benchmarks/mine").json()["rows"]
    row = next(r for r in mine if r["metric"] == "Cost per order")
    assert row["yours"] == 1000.0 and row["index"]["n"] >= 5 and row["verdict"] in ("better than most", "typical", "higher than most")
    assert with_role("creator").get("/benchmarks/mine").status_code == 403


def test_brand_with_no_activity_sees_blanks_not_errors():
    from conftest import approved_business
    rows = approved_business().get("/benchmarks/mine").json()["rows"]
    assert all(r["yours"] is None and r["verdict"] is None for r in rows)
