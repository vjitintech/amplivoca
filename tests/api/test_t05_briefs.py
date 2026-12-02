import uuid
from conftest import BRIEF, Client, approved_business, make_creator, with_role


def test_unverified_business_cannot_publish():
    b = with_role("business")
    r = b.post("/briefs", BRIEF)
    assert r.status_code == 403 and "verified" in r.json()["error"]["message"]


def test_brief_validation():
    b = approved_business()
    r = b.post("/briefs", dict(BRIEF, title="x", category="astrology", platforms=[], budget_min=500, budget_max=100))
    assert r.status_code == 422
    msg = r.json()["error"]["message"]
    assert "Title" in msg and "category" in msg and "platform" in msg and "Budget" in msg


def test_create_list_and_get_brief():
    b = approved_business()
    r = b.post("/briefs", dict(BRIEF, cities=["Hyderabad", "hyderabad"]))
    assert r.status_code == 200, r.text
    brief = r.json()
    assert brief["cities"] == ["hyderabad"] and brief["status"] == "open" and brief["invitations"] == {"sent": 0, "accepted": 0}
    assert any(x["id"] == brief["id"] for x in b.get("/briefs").json()["items"])
    assert b.get(f"/briefs/{brief['id']}").status_code == 200


def test_private_brief_hidden_from_other_creators():
    b = approved_business()
    brief = b.post("/briefs", dict(BRIEF, visibility="private")).json()
    c = with_role("creator")
    assert c.get(f"/briefs/{brief['id']}").status_code == 404
    assert all(x["id"] != brief["id"] for x in c.get("/briefs").json()["items"])
    pub = b.post("/briefs", BRIEF).json()
    assert c.get(f"/briefs/{pub['id']}").status_code == 200


def test_creator_search_filters():
    tag = "t05" + uuid.uuid4().hex[:5]
    make_creator(f"Hyd Tech {tag}", f"Gadget reviews {tag}", ["technology"], "Hyderabad", ["instagram"], followers=120_000)
    make_creator(f"Mumbai Food {tag}", f"Street food {tag}", ["food"], "Mumbai", ["youtube"], followers=8_000)
    b = approved_business()
    all_ = b.get("/creators", params={"q": tag}).json()["items"]
    assert len(all_) == 2
    assert [x["display_name"] for x in b.get("/creators", params={"q": tag, "category": "technology"}).json()["items"]] == [f"Hyd Tech {tag}"]
    assert len(b.get("/creators", params={"q": tag, "city": "MUMBAI"}).json()["items"]) == 1
    assert len(b.get("/creators", params={"q": tag, "platform": "youtube"}).json()["items"]) == 1
    assert len(b.get("/creators", params={"q": tag, "band": "mid"}).json()["items"]) == 1
    card = all_[0]
    assert card["socials"][0]["provenance"] == "self_declared"


def test_search_excludes_unavailable_and_suspended():
    from conftest import admin
    tag = "t05x" + uuid.uuid4().hex[:5]
    c1 = make_creator(f"Busy {tag}", f"x {tag}", ["technology"], "Pune", ["instagram"])
    c1.put("/creators/me", {"bio": f"x {tag}", "tags": ["technology"], "available": False})
    c2 = make_creator(f"Banned {tag}", f"x {tag}", ["technology"], "Pune", ["instagram"])
    admin().post(f"/admin/profiles/{c2.profile}/suspend", {"reason": "Confirmed fake followers"})
    b = approved_business()
    assert b.get("/creators", params={"q": tag}).json()["items"] == []


def test_search_requires_business_role():
    c = with_role("creator")
    assert c.get("/creators").status_code == 403
    assert Client().get("/creators").status_code == 401
