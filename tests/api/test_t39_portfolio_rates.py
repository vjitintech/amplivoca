"""T39: public creator portfolio (opt-in link, featured posts, no contacts) and indicative rate guidance."""
import httpx
from conftest import API, make_creator, with_role
from test_t35_claims_live import CAP, approved


def test_rate_guide_by_band_engagement_and_own_rate():
    c = make_creator("Rate Micro", "Food", ["food"], "Hyderabad", ["instagram"], followers=50_000, er=6.0, rate=(300_000, 500_000), formats=("reel", "story"))
    r = c.get("/rates/suggest").json()
    assert r["band"] == "micro" and r["platform"] == "instagram"
    reel = next(x for x in r["ranges"] if x["format"] == "reel")
    assert (reel["low"], reel["high"]) == (600_000, 3_000_000)  # +20% for strong engagement
    assert r["your_rate"]["position"] == "below"
    b = with_role("business")
    seen = b.get(f"/rates/suggest?profile={c.profile}").json()
    assert seen["band"] == "micro" and "your_rate" in seen
    assert b.get("/rates/suggest?profile=00000000-0000-0000-0000-000000000000").status_code == 404


def test_share_link_opt_in_slug_rules_and_public_page_without_contacts():
    c = make_creator("Portfolio Kiran", "Food", ["food"], "Hyderabad", ["instagram"])
    assert c.get("/creators/me/posts").json()["share"]["enabled"] is False
    assert c.put("/creators/me/share", {"enabled": True, "slug": "Bad Slug!"}).status_code == 422
    r = c.put("/creators/me/share", {"enabled": True}).json()
    assert r["enabled"] is True and r["slug"].startswith("portfolio-kiran-") and r["path"] == f"/p/{r['slug']}"
    p = httpx.get(f"{API}/public/creators/{r['slug']}")  # no sign-in
    assert p.status_code == 200
    d = p.json()
    assert d["display_name"] == "Portfolio Kiran" and d["verified"] is True and d["trust"]["level"]
    text = p.text.lower()
    assert "phone" not in text and "+91" not in text and "email" not in text
    other = make_creator("Slug Taker", "Food", ["food"], "Hyderabad", ["instagram"])
    assert other.put("/creators/me/share", {"enabled": True, "slug": r["slug"]}).status_code == 409
    c.put("/creators/me/share", {"enabled": False})
    assert httpx.get(f"{API}/public/creators/{r['slug']}").status_code == 404
    assert with_role("business").put("/creators/me/share", {"enabled": True}).status_code == 403


def test_featured_posts_only_own_and_still_up():
    b, c, deal = approved()
    c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/feat-1", "caption": CAP})
    c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/feat-2", "caption": CAP})
    posts = c.get("/creators/me/posts").json()["items"]
    gone = next(p for p in posts if p["url"].endswith("feat-2"))
    b.post(f"/live-posts/{gone['id']}/check", {"still_up": False, "note": "Deleted after a day"})
    keep = next(p for p in posts if p["url"].endswith("feat-1"))
    assert c.put("/creators/me/featured", {"post_ids": [gone["id"]]}).status_code == 422
    assert with_role("creator").put("/creators/me/featured", {"post_ids": [keep["id"]]}).status_code == 422
    items = c.put("/creators/me/featured", {"post_ids": [keep["id"]]}).json()["items"]
    assert [p["featured"] for p in items if p["id"] == keep["id"]] == [True]
    slug = c.put("/creators/me/share", {"enabled": True}).json()["slug"]
    d = httpx.get(f"{API}/public/creators/{slug}").json()
    assert [f["url"] for f in d["featured"]] == ["https://instagram.com/p/feat-1"] and d["featured"][0]["brand"]
