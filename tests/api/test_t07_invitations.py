import uuid
from conftest import BRIEF, admin, approved_business, make_creator, with_role


def setup():
    c = make_creator(f"Inv {uuid.uuid4().hex[:4]}", "Tech", ["technology"], "Hyderabad", ["instagram"])
    b = approved_business()
    brief = b.post("/briefs", BRIEF).json()
    return b, c, brief


def test_invite_accept_creates_deal():
    b, c, brief = setup()
    r = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile, "message": "Love your reels!"})
    assert r.status_code == 200 and r.json()["status"] == "sent"
    inbox = c.get("/invitations/mine").json()["items"]
    inv = next(i for i in inbox if i["brief"]["id"] == brief["id"])
    assert inv["from"] == "Acme Learning Pvt Ltd" and inv["message"] == "Love your reels!" and inv["deal_id"] is None
    r = c.post(f"/invitations/{inv['id']}/respond", {"accept": True})
    assert r.status_code == 200 and r.json()["status"] == "accepted" and r.json()["deal_id"]
    assert b.get(f"/briefs/{brief['id']}").json()["invitations"] == {"sent": 1, "accepted": 1}
    m = next(x for x in b.get(f"/briefs/{brief['id']}/matches").json()["items"] if x["creator"]["profile_id"] == c.profile)
    assert m["invitation"] == "accepted"


def test_decline_creates_no_deal_and_cannot_respond_twice():
    b, c, brief = setup()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    r = c.post(f"/invitations/{inv['id']}/respond", {"accept": False})
    assert r.json() == {"id": inv["id"], "status": "declined", "deal_id": None}
    assert c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).status_code == 409


def test_duplicate_invitation_rejected():
    b, c, brief = setup()
    assert b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).status_code == 200
    r = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile})
    assert r.status_code == 409 and "already invited" in r.json()["error"]["message"]


def test_cannot_invite_suspended_or_to_others_brief():
    b, c, brief = setup()
    admin().post(f"/admin/profiles/{c.profile}/suspend", {"reason": "Policy violation confirmed"})
    assert b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).status_code == 409
    other = approved_business()
    c2 = make_creator("Other", "x", ["technology"], "Pune", ["instagram"])
    assert other.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c2.profile}).status_code == 404


def test_only_invited_creator_can_respond():
    b, c, brief = setup()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    intruder = with_role("creator")
    assert intruder.post(f"/invitations/{inv['id']}/respond", {"accept": True}).status_code == 404
    # invited creator can now see the (public) brief; the business cannot respond
    assert b.post(f"/invitations/{inv['id']}/respond", {"accept": True}).status_code == 403
