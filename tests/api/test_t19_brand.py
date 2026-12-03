"""T19: brand type, deal list shows the open offer amount, wording fixes."""
from conftest import ORG, future, make_deal, with_role


def test_brand_kind_saved_and_returned():
    b = with_role("business", "Neha Founder")
    r = b.post("/organisations", dict(ORG, brand_kind="startup"))
    assert r.status_code == 200, r.text
    assert r.json()["organisation"]["brand_kind"] == "startup"
    assert b.get("/organisations/mine").json()["organisation"]["brand_kind"] == "startup"


def test_brand_kind_defaults_to_company_and_rejects_unknown():
    b = with_role("business")
    assert b.post("/organisations", ORG).json()["organisation"]["brand_kind"] == "company"
    r = b.post("/organisations", dict(ORG, brand_kind="pirate"))
    assert r.status_code == 422 and "best describes" in r.json()["error"]["message"]


def test_every_brand_kind_accepted():
    b = with_role("business")
    for k in ["company", "startup", "small_business", "solo_professional", "ngo", "agency"]:
        assert b.post("/organisations", dict(ORG, brand_kind=k)).json()["organisation"]["brand_kind"] == k


def test_deal_list_shows_open_offer_amount_before_terms():
    b, c, deal = make_deal()
    row = lambda who: next(d for d in who.get("/deals/mine").json()["items"] if d["id"] == deal)
    assert row(b)["value"] is None and row(b)["offer_value"] is None
    c.post(f"/deals/{deal}/offers", {"amount": 1_800_000, "scope": "2 Instagram reels in Telugu", "due_on": future()})
    assert row(b)["offer_value"] == 1_800_000 and row(c)["offer_value"] == 1_800_000
