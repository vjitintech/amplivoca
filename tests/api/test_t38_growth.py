"""T38: guided growth loop — learn → brief → launch → measure → scale — driven by the brand's real progress."""
from urllib.parse import unquote
from conftest import BRIEF, approved_business, future, make_creator, recruiting_campaign, with_role
from test_t34_templates_proof import run

TASTE = {"type": "taste", "brand": "Ragi Crunch Bar"}


def states(b):
    return [s["state"] for s in b.get("/growth").json()["steps"]]


def test_new_brand_starts_at_learn():
    b = approved_business()
    g = b.get("/growth").json()
    assert [s["state"] for s in g["steps"]] == ["next", "todo", "todo", "todo", "todo"] and g["done"] == 0
    assert g["next"]["key"] == "learn" and g["next"]["action"]["href"] == "/campaigns/new?study=taste"
    assert g["steps"][1]["action"]["href"] == "/briefs/new"
    assert with_role("creator").get("/growth").status_code == 403


def test_loop_advances_with_real_progress_and_drafts_brief_from_feedback():
    b, l, cid = recruiting_campaign(target=6, study=TASTE)
    run(cid, l, lambda i, t: {"liking": 4, "taste": 4, "sweetness": "Just right", "salt": "Just right", "texture": "Just right", "intent": 4, "comment": "Crunchy and filling"}, 5)
    g = b.get("/growth").json()
    assert [s["state"] for s in g["steps"]][:2] == ["done", "next"]
    assert g["steps"][0]["action"]["href"] == f"/campaigns/{cid}"
    assert g["next"]["action"]["href"] == f"/briefs/new?from_campaign={cid}"
    d = b.get(f"/growth/brief-draft?campaign={cid}").json()
    assert d["responses"] == 5 and d["title"] == "Creator content for Ragi Crunch Bar"
    assert "crunchy" in d["keywords"] and "Ragi Crunch Bar" in d["objective"]
    assert any(c["theme"] for c in d["concerns"])  # FEEDBACK's what_to_improve gives a concern
    assert "concern" in d["objective"]
    # brief, invite, terms, approved draft, live post -> measure is next, prefilled with the post link
    brief = b.post("/briefs", dict(BRIEF, keywords=d["keywords"][:4])).json()
    assert states(b)[1] == "done"
    c = make_creator("Loop Creator", "Food", ["food"], "Hyderabad", ["instagram"])
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    deal = c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).json()["deal_id"]
    o = c.post(f"/deals/{deal}/offers", {"amount": 1_000_000, "scope": "1 reel with honest review", "due_on": future()}).json()["offers"][0]
    b.post(f"/offers/{o['id']}/accept", {"deliverables": "1 reel with #ad", "review_days": 5})
    dr = c.post(f"/deals/{deal}/drafts", {"caption": "#ad Crunchy ragi bar after my run"}).json()["items"][0]
    b.post(f"/drafts/{dr['id']}/review", {"approve": True})
    c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/loop-1", "caption": "#ad Crunchy ragi bar after my run"})
    g = b.get("/growth").json()
    assert [s["state"] for s in g["steps"]] == ["done", "done", "done", "next", "todo"] and g["done"] == 3
    href = g["next"]["action"]["href"]
    assert href.startswith("/campaigns/new?study=brand_lift&url=") and "https://instagram.com/p/loop-1" in unquote(href)


def test_brief_draft_is_private_to_the_owner():
    b, l, cid = recruiting_campaign(target=2, study=TASTE)
    assert approved_business().get(f"/growth/brief-draft?campaign={cid}").status_code == 404
