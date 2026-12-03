"""T31: two-way trust score (creators and brands, from on-platform history) and bot/repeat click filtering."""
import httpx
from conftest import API, BROWSER_UA, admin, agreed_deal, human_click, with_role
from test_t10_disputes import find, open_dispute, submitted
from test_t28_on_platform import completed_deal


def trust(client, pid):
    r = client.get(f"/trust/{pid}")
    assert r.status_code == 200, r.text
    return r.json()


def test_new_profiles_start_as_building_with_reasons():
    c = with_role("creator")
    t = trust(c, c.profile)
    assert t["new"] is True and t["level"] == "Building" and 0 <= t["score"] < 55
    assert [p["key"] for p in t["parts"]] == ["identity", "reliability", "reputation", "experience"]
    assert all(p["reason"] and p["points"] <= p["max"] for p in t["parts"])
    assert sum(p["max"] for p in t["parts"]) == 100


def test_completed_deals_and_good_reviews_raise_both_sides():
    b, c, deal = completed_deal()
    before_c, before_b = trust(b, c.profile)["score"], trust(c, b.profile)["score"]
    assert b.post(f"/deals/{deal}/ratings", {"score": 5}).status_code in (200, 201)
    assert c.post(f"/deals/{deal}/ratings", {"score": 5}).status_code in (200, 201)
    after_c, after_b = trust(b, c.profile), trust(c, b.profile)
    assert after_c["score"] > before_c and after_b["score"] > before_b
    exp = next(p for p in after_c["parts"] if p["key"] == "experience")
    assert exp["points"] >= 1
    # the brand is scored too, and verified brands get identity points
    assert next(p for p in after_b["parts"] if p["key"] == "identity")["points"] >= 15


def test_lost_dispute_lowers_reliability_for_the_losing_side():
    b, c, deal, mid = submitted(500_000)
    clean = next(p for p in trust(b, c.profile)["parts"] if p["key"] == "reliability")["points"]
    open_dispute(b, mid)
    admin().post(f"/admin/disputes/{find(mid)['id']}/decide", {"outcome": "refund", "note": "Deliverables were not published."})
    lost = next(p for p in trust(b, c.profile)["parts"] if p["key"] == "reliability")
    assert lost["points"] < clean and "dispute" in lost["reason"].lower()


def test_trust_shown_on_creator_and_brand_profiles_and_unknown_404():
    b, c, _ = completed_deal()
    assert b.get(f"/creators/{c.profile}").json()["trust"]["level"]
    assert c.get(f"/brands/{b.profile}").json()["trust"]["score"] >= 0
    assert b.get("/trust/00000000-0000-0000-0000-000000000000").status_code == 404
    assert httpx.get(API + f"/trust/{c.profile}").status_code == 401


def test_bot_previews_and_repeat_visits_are_not_counted():
    b, _, deal, _ = agreed_deal(amount=1_000_000)
    path = b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example/app"}).json()["tracking"]["path"]
    url = API + path
    for ua in ("facebookexternalhit/1.1", "WhatsApp/2.23.20", "Googlebot/2.1", "python-httpx/0.27", ""):
        r = httpx.get(url, follow_redirects=False, headers={"user-agent": ua, "x-forwarded-for": "10.9.9.9"})
        assert r.status_code == 302  # bots still get redirected, just not counted
    for _ in range(3):  # the same person tapping three times
        assert human_click(url, 7).status_code == 302
    human_click(url, 8)
    human_click(url, 9)
    res = b.get(f"/deals/{deal}/results").json()
    assert res["clicks"] == 3 and res["filtered_clicks"] == 7
    # a new browser on the same IP counts as a different visitor
    httpx.get(url, follow_redirects=False, headers={"user-agent": BROWSER_UA + " Edg/126", "x-forwarded-for": "10.1.0.8"})
    assert b.get(f"/deals/{deal}/results").json()["clicks"] == 4


def test_no_raw_ip_is_stored():
    import subprocess
    b, _, deal, _ = agreed_deal(amount=1_000_000)
    path = b.post(f"/deals/{deal}/tracking", {"destination_url": "https://acme.example"}).json()["tracking"]["path"]
    human_click(API + path, 42)
    out = subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-At", "-c", f"SELECT visitor FROM deal_click WHERE deal_id = '{deal}'"], capture_output=True, text=True)
    if out.returncode != 0:
        import pytest
        pytest.skip("psql not available")
    rows = out.stdout.split()
    assert len(rows) == 1 and len(rows[0]) == 64 and "10.1." not in rows[0]
