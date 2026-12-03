"""T25: tracked link + promo code per deal, click counting, recorded sales, cost per result."""
import httpx
from conftest import API, agreed_deal, make_deal, with_role


def test_brand_sets_up_tracking_creator_sees_it_clicks_counted():
    b, c, deal, _ = agreed_deal(amount=2_000_000)
    assert c.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example/app"}).status_code == 403
    r = b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example/app"})
    assert r.status_code == 200, r.text
    t = r.json()["tracking"]
    assert t["promo_code"].count("-") == 1 and t["path"].startswith("/r/")
    assert c.get(f"/deals/{deal}/results").json()["tracking"]["promo_code"] == t["promo_code"]
    for _ in range(3):
        f = httpx.get(API + t["path"], follow_redirects=False)
        assert f.status_code == 302 and f.headers["location"] == "https://acme.example/app" and f.headers["cache-control"] == "no-store"
    res = b.get(f"/deals/{deal}/results").json()
    assert res["clicks"] == 3 and res["cost"] == 2_000_000 and res["cost_per_click"] == 2_000_000 // 3


def test_custom_promo_code_validated_and_unique():
    b, _, deal, _ = agreed_deal()
    assert b.post(f"/deals/{deal}/tracking", {"destination_url": "https://x.example", "promo_code": "bad code"}).status_code == 422
    code = "ACME" + __import__("uuid").uuid4().hex[:6].upper()
    assert b.post(f"/deals/{deal}/tracking", {"destination_url": "https://x.example", "promo_code": code.lower()}).json()["tracking"]["promo_code"] == code
    b2, _, deal2, _ = agreed_deal()
    r = b2.post(f"/deals/{deal2}/tracking", {"destination_url": "https://y.example", "promo_code": code})
    assert r.status_code == 409 and "already used" in r.json()["error"]["message"]
    assert b.post(f"/deals/{deal}/tracking", {"destination_url": "ftp://x"}).status_code == 422


def test_sales_recorded_by_brand_give_cost_per_order_and_return():
    b, c, deal, _ = agreed_deal(amount=2_000_000)
    b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example"})
    assert c.post(f"/deals/{deal}/sales", {"orders": 5, "revenue": 100_000}).status_code == 403
    assert b.post(f"/deals/{deal}/sales", {"orders": 0, "revenue": 0}).status_code == 422
    assert b.post(f"/deals/{deal}/sales", {"orders": 1, "revenue": 1, "period_on": "2999-01-01"}).status_code == 422
    b.post(f"/deals/{deal}/sales", {"orders": 30, "revenue": 4_500_000, "note": "Week 1"})
    res = b.post(f"/deals/{deal}/sales", {"orders": 10, "revenue": 1_500_000}).json()
    assert res["orders"] == 40 and res["revenue"] == 6_000_000
    assert res["cost_per_order"] == 50_000 and res["return_on_spend"] == 3.0
    assert len(res["sales"]) == 2


def test_strangers_cannot_see_results_and_unknown_link_404():
    _, _, deal = make_deal()
    assert with_role("business").get(f"/deals/{deal}/results").status_code == 404
    assert httpx.get(API + "/r/nopenope", follow_redirects=False).status_code == 404
