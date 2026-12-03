"""T40: saved creator shortlists (bulk invite to a brief) and reusable contract templates."""
from conftest import BRIEF, approved_business, future, make_creator, with_role


def test_shortlist_crud_and_privacy():
    b = approved_business()
    c1 = make_creator("Short One", "Food", ["food"], "Hyderabad", ["instagram"])
    l = b.post("/shortlists", {"name": "Diwali food creators"}).json()
    assert b.post("/shortlists", {"name": "Diwali food creators"}).status_code == 409
    assert b.post("/shortlists", {"name": "x"}).status_code == 422
    d = b.post(f"/shortlists/{l['id']}/items", {"creator_profile": c1.profile, "note": "Great Telugu voice"}).json()
    assert d["items"][0]["display_name"] == "Short One" and d["items"][0]["note"] == "Great Telugu voice" and d["items"][0]["band"] == "micro"
    b.post(f"/shortlists/{l['id']}/items", {"creator_profile": c1.profile, "note": "updated"})  # no duplicates
    lists = b.get("/shortlists").json()["items"]
    assert lists[0]["count"] == 1 and lists[0]["members"] == [c1.profile]
    assert b.post(f"/shortlists/{l['id']}/items", {"creator_profile": b.profile}).status_code == 404  # not a creator
    other = approved_business()
    assert other.get(f"/shortlists/{l['id']}").status_code == 404
    assert other.post(f"/shortlists/{l['id']}/items", {"creator_profile": c1.profile}).status_code == 404
    assert with_role("creator").get("/shortlists").status_code == 403
    assert b.delete(f"/shortlists/{l['id']}/items/{c1.profile}").json()["items"] == []
    assert b.delete(f"/shortlists/{l['id']}").status_code == 200 and b.get("/shortlists").json()["items"] == []


def test_invite_whole_shortlist_skips_unavailable_unverified_and_already_invited():
    b = approved_business()
    ok1 = make_creator("Bulk Ok One", "Tech", ["technology"], "Hyderabad", ["instagram"])
    ok2 = make_creator("Bulk Ok Two", "Tech", ["technology"], "Hyderabad", ["instagram"])
    unver = make_creator("Bulk Unverified", "Tech", ["technology"], "Hyderabad", ["instagram"], approve=False)
    busy = make_creator("Bulk Busy", "Tech", ["technology"], "Hyderabad", ["instagram"])
    busy.put("/creators/me", {"bio": "Tech", "tags": ["technology"], "city": "Hyderabad", "languages": ["telugu"], "formats": ["reel"], "available": False})
    brief = b.post("/briefs", BRIEF).json()
    b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": ok2.profile})
    l = b.post("/shortlists", {"name": "Tech launch"}).json()
    for c in (ok1, ok2, unver, busy):
        b.post(f"/shortlists/{l['id']}/items", {"creator_profile": c.profile})
    r = b.post(f"/shortlists/{l['id']}/invite", {"brief_id": brief["id"], "message": "Loved your reviews!"}).json()
    assert [x["name"] for x in r["invited"]] == ["Bulk Ok One"]
    reasons = {x["name"]: x["reason"] for x in r["skipped"]}
    assert reasons == {"Bulk Ok Two": "already invited", "Bulk Unverified": "not verified yet", "Bulk Busy": "not taking new work"}
    assert any(i["brief"]["id"] == brief["id"] for i in ok1.get("/invitations/mine").json()["items"])
    assert approved_business().post(f"/shortlists/{l['id']}/invite", {"brief_id": brief["id"]}).status_code == 404


def test_contract_templates_starters_custom_and_compose():
    b = approved_business()
    items = b.get("/contract-templates").json()["items"]
    starters = [t for t in items if t["starter"]]
    assert {t["name"] for t in starters} >= {"Instagram reel package", "YouTube integration", "UGC for ads (no posting)"}
    reel = next(t for t in starters if t["name"] == "Instagram reel package")
    assert reel["deliverables_text"].endswith("No posts for directly competing brands for 30 days after posting.")
    assert b.post("/contract-templates", {"name": "x", "deliverables": "short", "review_days": 30, "revisions": 9, "exclusivity_days": 999}).status_code == 422
    t = b.post("/contract-templates", {"name": "Diwali reel", "deliverables": "1 reel + 2 stories with #ad at the start", "usage_rights": "Reshare 3 months",
                                       "review_days": 4, "revisions": 2, "exclusivity_days": 15}).json()
    assert t["deliverables_text"] == "1 reel + 2 stories with #ad at the start\nIncludes up to 2 rounds of revisions.\nNo posts for directly competing brands for 15 days after posting."
    other = approved_business()
    assert all(x["id"] != t["id"] for x in other.get("/contract-templates").json()["items"])
    assert other.delete(f"/contract-templates/{t['id']}").status_code == 404
    assert b.delete(f"/contract-templates/{reel['id']}").status_code == 404  # starters can't be deleted
    # the composed text is accepted as deal terms
    c = make_creator("Tpl Creator", "Food", ["food"], "Hyderabad", ["instagram"])
    brief = b.post("/briefs", BRIEF).json()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    deal = c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).json()["deal_id"]
    o = c.post(f"/deals/{deal}/offers", {"amount": 1_000_000, "scope": "1 reel + 2 stories", "due_on": future()}).json()["offers"][0]
    v = b.post(f"/offers/{o['id']}/accept", {"deliverables": t["deliverables_text"], "usage_rights": t["usage_rights"], "review_days": t["review_days"]}).json()
    assert v["terms"]["deliverables"].startswith("1 reel + 2 stories") and v["status"] == "terms_agreed"
    assert b.delete(f"/contract-templates/{t['id']}").status_code == 200
