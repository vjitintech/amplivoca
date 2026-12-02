import uuid
from conftest import BRIEF, admin, agreed_deal, approved_business, participant, recruiting_campaign, with_role


def stats(c):
    d = c.get("/dashboard").json()
    return {s["label"]: s["value"] for s in d["stats"]}, d


def test_business_dashboard_counts_and_setup():
    b = with_role("business")
    s, d = stats(b)
    assert [x["done"] for x in d["setup"]] == [False, False, False, False] and d["actions"] == []
    b = approved_business()
    b.post("/briefs", BRIEF)
    s, d = stats(b)
    assert s["Open briefs"] == 1 and [x["done"] for x in d["setup"]] == [True, True, True, False]


def test_action_items_follow_the_deal():
    b, c, deal, mid = agreed_deal(500_000)
    s, d = stats(b)
    assert d["actions"][0]["label"] == "1 milestone to fund"
    b.post(f"/milestones/{mid}/fund")
    s, d = stats(c)
    assert any(a["label"] == "1 funded milestone to deliver" for a in d["actions"])
    c.post(f"/milestones/{mid}/evidence", {"description": "Delivered both reels with disclosure", "url": f"https://x.com/{uuid.uuid4().hex[:6]}"})
    s, d = stats(b)
    assert any(a["label"] == "1 delivery to review" for a in d["actions"])
    b.post(f"/milestones/{mid}/approve")
    s, d = stats(c)
    assert s["Earned"] == 500_000 and s["Completed"] == 1
    s, d = stats(b)
    assert s["Paid to partners"] == 500_000 and d["actions"] == []


def test_lead_and_participant_dashboards():
    b, l, cid = recruiting_campaign()
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    s, d = stats(p)
    assert s["In progress"] == 1
    p.post(f"/participations/{pid}/consent")
    p.post(f"/participations/{pid}/submit", {"rating": 4, "what_worked": "Clear lessons", "what_to_improve": "Slow OTP", "evidence": f"shot {uuid.uuid4().hex}"})
    s, d = stats(l)
    assert s["Submissions to verify"] == 1 and s["Campaigns you lead"] == 1
    l.post(f"/participations/{pid}/verify", {"approve": True})
    s, d = stats(p)
    assert s["Earned"] == 20_000 and s["Completed & paid"] == 1


def test_admin_dashboard():
    s, d = stats(admin())
    assert {"Pending verifications", "Open disputes", "Collected via partner", "Platform fees"} <= set(s)
