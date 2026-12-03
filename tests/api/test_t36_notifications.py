"""T36: in-app notification centre — the right person is told about invitations, offers, payments, drafts and checks."""
from conftest import BRIEF, approved_business, future, make_creator, with_role
from test_t09_payments import EV


def titles(c):
    return [n["title"] for n in c.get("/notifications").json()["items"]]


def test_full_deal_journey_notifies_each_side():
    c = make_creator("Kiran Notif", "Tech", ["technology"], "Hyderabad", ["instagram"])
    assert any("verified" in t for t in titles(c))  # verification approved
    b = approved_business()
    brief = b.post("/briefs", BRIEF).json()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    n = c.get("/notifications").json()
    top = n["items"][0]
    assert "invited you" in top["title"] and "Acme Learning" in top["title"] and top["link"] == "/invitations" and top["read"] is False
    deal = c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).json()["deal_id"]
    t = b.get("/notifications").json()["items"][0]
    assert "accepted your invitation" in t["title"] and t["link"] == f"/deals/{deal}"
    o = c.post(f"/deals/{deal}/offers", {"amount": 2_000_000, "scope": "2 Instagram reels + 3 stories", "due_on": future()}).json()["offers"][0]
    assert titles(b)[0].startswith("New offer from Kiran Notif")
    mid = b.post(f"/offers/{o['id']}/accept", {"deliverables": "2 reels with #ad", "review_days": 5}).json()["milestones"][0]["id"]
    assert titles(c)[0].startswith("Terms agreed with Acme Learning")
    b.post(f"/milestones/{mid}/fund")
    assert "payment on hold" in titles(c)[0]
    c.post(f"/milestones/{mid}/evidence", EV)
    assert "submitted work for review" in titles(b)[0]
    b.post(f"/milestones/{mid}/approve")
    assert "payment released" in titles(c)[0]
    d = c.post(f"/deals/{deal}/drafts", {"caption": "#ad Exam snack hack"}).json()["items"][0]
    assert "shared a draft" in titles(b)[0]
    b.post(f"/drafts/{d['id']}/review", {"approve": False, "note": "Shorter please"})
    latest = c.get("/notifications").json()["items"][0]
    assert "asked for changes" in latest["title"] and latest["body"] == "Shorter please"


def test_unread_count_mark_read_and_read_all():
    c = make_creator("Read Tester", "Tech", ["technology"], "Hyderabad", ["instagram"])
    b = approved_business()
    for _ in range(2):
        brief = b.post("/briefs", BRIEF).json()
        b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile})
    before = c.get("/notifications/unread").json()["unread"]
    assert before >= 3
    first = c.get("/notifications?unread=true").json()["items"][0]
    assert c.post(f"/notifications/{first['id']}/read").json()["unread"] == before - 1
    assert b.post(f"/notifications/{first['id']}/read").status_code == 404  # not theirs
    assert c.post(f"/notifications/{first['id']}/read").json()["unread"] == before - 1  # idempotent
    assert c.post("/notifications/read-all").json()["unread"] == 0
    assert c.get("/notifications?unread=true").json()["items"] == []
    assert all(n["read"] for n in c.get("/notifications").json()["items"])


def test_inbox_is_per_role_profile():
    u = with_role("business", "Two Hats")
    assert u.get("/notifications").json() == {"unread": 0, "items": []}
