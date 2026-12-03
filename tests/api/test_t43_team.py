"""T43: team accounts and agencies — invite by phone with a role, accept, switch in, role limits enforced."""
from conftest import BRIEF, agreed_deal, approved_business, login, new_phone


def join(owner, role, phone=None):
    phone = phone or new_phone()
    r = owner.post("/team/invites", {"phone": phone, "role": role})
    assert r.status_code == 200, r.text
    c, _ = login(phone, f"Team {role}")
    inv = c.get("/me/team-invites").json()["items"]
    assert inv and inv[0]["role"] == role
    me = c.post(f"/team-invites/{inv[0]['id']}/answer", {"accept": True}).json()
    team = next(p for p in me["profiles"] if p.get("team_role") == role and p["id"] == owner.profile)
    assert team["org_name"] == "Acme Learning Pvt Ltd" and team["role"] == "business"
    c.profile = owner.profile
    return c, phone


def test_manager_runs_campaigns_but_cannot_move_money_or_manage_team():
    b, cr, deal, mid = agreed_deal()
    m, _ = join(b, "manager")
    assert m.get("/briefs").status_code == 200
    assert m.post("/briefs", BRIEF).status_code == 200
    r = m.post(f"/milestones/{mid}/fund")
    assert r.status_code == 403 and "team role (manager)" in r.json()["error"]["message"]
    assert m.post("/wallet/top-up", {"amount": 100_000}).status_code == 403
    assert m.post("/team/invites", {"phone": new_phone(), "role": "viewer"}).status_code == 403
    assert m.get("/team").json()["you"] == "manager"
    assert b.post(f"/milestones/{mid}/fund").status_code == 200  # owner still can


def test_viewer_reads_only_and_admin_can_do_everything():
    b, cr, deal, mid = agreed_deal()
    v, _ = join(b, "viewer")
    assert v.get(f"/deals/{deal}").status_code == 200
    assert v.post("/briefs", BRIEF).status_code == 403
    assert v.post("/notifications/read-all").status_code == 200
    a, _ = join(b, "admin")
    assert a.post("/wallet/top-up", {"amount": 100_000}).status_code == 200
    assert a.post(f"/milestones/{mid}/fund").status_code == 200
    assert a.post("/team/invites", {"phone": new_phone(), "role": "viewer"}).status_code == 200


def test_role_change_removal_and_invite_rules():
    b = approved_business()
    m, phone = join(b, "manager")
    members = b.get("/team").json()["members"]
    mid = next(x["id"] for x in members if x["status"] == "active")
    assert "••••" in members[0]["phone"]  # numbers are masked
    b.put(f"/team/members/{mid}", {"role": "viewer"})
    assert m.post("/briefs", BRIEF).status_code == 403
    b.delete(f"/team/members/{mid}")
    r = m.get("/briefs")
    assert r.status_code == 403 and "does not belong" in r.json()["error"]["message"]
    owner_phone = b.get("/me").json()["account"]["phone"]
    assert b.post("/team/invites", {"phone": owner_phone, "role": "admin"}).status_code == 422
    assert b.post("/team/invites", {"phone": new_phone(), "role": "god"}).status_code == 422
    stranger, _ = login(new_phone(), "Stranger")
    pend = b.post("/team/invites", {"phone": new_phone(), "role": "viewer"}).json()["members"]
    pid = next(x["id"] for x in pend if x["status"] == "invited")
    assert stranger.post(f"/team-invites/{pid}/answer", {"accept": True}).status_code == 404  # not their number


def test_agency_serves_several_brands():
    b1, b2 = approved_business("Brand One"), approved_business("Brand Two")
    phone = new_phone()
    join(b1, "manager", phone)
    b2.post("/team/invites", {"phone": phone, "role": "manager"})
    c, _ = login(phone, "Agency Person")
    inv = c.get("/me/team-invites").json()["items"]
    me = c.post(f"/team-invites/{inv[0]['id']}/answer", {"accept": True}).json()
    teams = {p["id"] for p in me["profiles"] if p.get("team_role")}
    assert teams == {b1.profile, b2.profile}
    for pid in teams:
        c.profile = pid
        assert c.get("/briefs").status_code == 200
