"""T20: free niche keywords for creators and briefs; keyword-based matching and search."""
import uuid
from conftest import BRIEF, Client, approved_business, make_creator, with_role


def kw_brief(**over):
    b = dict(BRIEF)
    b.pop("category", None)
    b.update(over)
    return b


def test_creator_keywords_free_text_normalised_and_order_kept():
    c = with_role("creator")
    r = c.put("/creators/me", {"bio": "Healthy food", "tags": ["  Healthy Millet  Recipes ", "#telugu", "healthy millet recipes"], "languages": [], "formats": []})
    assert r.status_code == 200, r.text
    assert c.get("/creators/me").json()["tags"] == ["healthy millet recipes", "telugu"]


def test_creator_keyword_limits():
    c = with_role("creator")
    too_many = [f"keyword {i}" for i in range(13)]
    r = c.put("/creators/me", {"bio": "x", "tags": too_many, "languages": [], "formats": []})
    assert r.status_code == 422 and "at most 12" in r.json()["error"]["message"]
    r = c.put("/creators/me", {"bio": "x", "tags": ["a"], "languages": [], "formats": []})
    assert r.status_code == 422 and "2 to 40" in r.json()["error"]["message"]


def test_brief_with_keywords_only():
    b = approved_business()
    r = b.post("/briefs", kw_brief(keywords=["Millet Snacks", "college students in hyderabad", "telugu"]))
    assert r.status_code == 200, r.text
    v = r.json()
    assert v["keywords"] == ["millet snacks", "college students in hyderabad", "telugu"]
    assert v["category"] == "general"


def test_brief_needs_keywords_or_category():
    b = approved_business()
    r = b.post("/briefs", kw_brief(keywords=[]))
    assert r.status_code == 422 and "keyword" in r.json()["error"]["message"]
    assert b.post("/briefs", BRIEF).status_code == 200  # older category-based briefs still work


def test_keyword_matching_ranks_overlap_first_and_explains_it():
    tag = uuid.uuid4().hex[:6]
    good = make_creator(f"Lakshmi {tag}", "Millet recipes in Telugu", [f"healthy millet{tag} snacks", "telugu cooking"], "hyderabad", ["instagram"], er=6.0)
    make_creator(f"Rohit {tag}", "Car reviews", ["car reviews", "bike modifications"], "hyderabad", ["instagram"])
    b = approved_business()
    brief = b.post("/briefs", kw_brief(keywords=[f"millet{tag} snacks", "telugu"])).json()
    items = b.get(f"/briefs/{brief['id']}/matches").json()["items"]
    top = items[0]
    assert top["creator"]["profile_id"] == good.profile
    assert any(f"millet{tag} snacks" in r for r in top["reasons"])
    others = [f for m in items[1:] for f in m["factors"] if f["key"] == "category"]
    assert all(f["sub"] < 1.0 for f in others)


def test_invitation_shows_brief_keywords():
    tag = uuid.uuid4().hex[:6]
    c = make_creator(f"Sana {tag}", "Snack reviews", ["snack reviews"], "hyderabad", ["instagram"])
    b = approved_business()
    brief = b.post("/briefs", kw_brief(keywords=["snack reviews"])).json()
    b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile, "message": "Hi"})
    inv = c.get("/invitations/mine").json()["items"][0]
    assert inv["brief"]["keywords"] == ["snack reviews"]


def test_search_finds_creators_by_their_keywords():
    tag = uuid.uuid4().hex[:6]
    make_creator(f"Veda {tag}", "Plain bio", [f"zzz{tag} pottery workshops"], "pune", ["instagram"])
    b = approved_business()
    items = b.get(f"/creators?q=zzz{tag}").json()["items"]
    assert [i["display_name"] for i in items] == [f"Veda {tag}"]


def test_meta_exposes_broad_keyword_examples():
    m = Client().get("/meta/categories").json()
    assert "lifestyle" in m["broad_keywords"] and m["max_keywords"] == 12
