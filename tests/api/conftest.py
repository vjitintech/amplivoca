import os, uuid, httpx, pytest

API = os.environ.get("API", "http://127.0.0.1:8080/api/v1")


BROWSER_UA = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Mobile Safari/537.36"


def human_click(url, n=0):
    """A click from a distinct real-looking visitor (browser UA, own IP); bots and repeats are filtered."""
    return httpx.get(url, follow_redirects=False, headers={"user-agent": BROWSER_UA, "x-forwarded-for": f"10.1.{n // 250}.{n % 250 + 1}"}, timeout=15)


class Client:
    def __init__(self, token=None, profile=None):
        self.token, self.profile = token, profile

    def _h(self):
        h = {}
        if self.token:
            h["authorization"] = f"Bearer {self.token}"
        if self.profile:
            h["x-role-profile"] = self.profile
        return h

    def get(self, path, **kw):
        return httpx.get(API + path, headers=self._h(), timeout=15, **kw)

    def post(self, path, json=None, **kw):
        return httpx.post(API + path, json=json if json is not None else {}, headers=self._h(), timeout=15, **kw)

    def delete(self, path):
        return httpx.delete(API + path, headers=self._h(), timeout=15)

    def put(self, path, json=None):
        return httpx.put(API + path, json=json or {}, headers=self._h(), timeout=15)


def new_phone():
    return "+9198" + str(uuid.uuid4().int)[:8]


def login(phone=None, name="Test User"):
    phone = phone or new_phone()
    r = httpx.post(API + "/auth/otp/request", json={"phone": phone}, timeout=15)
    assert r.status_code == 200, r.text
    code = r.json()["dev_code"]
    r = httpx.post(API + "/auth/otp/verify", json={"phone": phone, "code": code, "display_name": name}, timeout=15)
    assert r.status_code == 200, r.text
    d = r.json()
    return Client(d["access_token"]), d


def with_role(role, name="Test User", phone=None):
    c, d = login(phone, name)
    r = c.post("/me/profiles", {"role": role})
    assert r.status_code in (200, 201), r.text
    c.profile = r.json()["id"]
    return c


_ADMIN = None


def admin():
    """Seeded admin account (dev only): phone +910000000001. Signed in once per test session,
    because the OTP endpoint is (correctly) rate-limited per phone."""
    global _ADMIN
    if _ADMIN is None:
        c, d = login("+910000000001", "Platform Admin")
        prof = next(p for p in d["profiles"] if p["role"] == "admin")
        c.profile = prof["id"]
        _ADMIN = c
    return _ADMIN


@pytest.fixture
def anon():
    return Client()


ORG = {"legal_name": "Acme Learning Pvt Ltd", "entity_type": "company", "cin": "U72900TG2020PTC123456", "pan": "ABCDE1234F"}


def complete_checklist(profile_id, status="verified"):
    """T23: brands are approved only after every checklist item is reviewed."""
    a = admin()
    row = next((x for x in a.get("/admin/brands").json()["items"] if x["profile_id"] == profile_id), None)
    if row:
        for it in a.get(f"/admin/brands/{row['org_id']}").json()["checklist"]:
            assert a.put(f"/admin/brands/{row['org_id']}/items/{it['item']}", {"status": status}).status_code == 200
    return row


def approve_profile(profile_id):
    complete_checklist(profile_id)
    a = admin()
    items = a.get("/admin/verifications?status=pending").json()["items"]
    case = next(c for c in items if c["profile_id"] == profile_id)
    r = a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "approve"})
    assert r.status_code == 200, r.text


def approved_business(name="Acme Founder"):
    b = with_role("business", name)
    assert b.post("/organisations", ORG).status_code == 200
    approve_profile(b.profile)
    return b


def make_creator(name, bio, tags, city, platforms, followers=50_000, er=4.0, rate=(1_000_000, 2_500_000), formats=("reel",), approve=True):
    c = with_role("creator", name)
    r = c.put("/creators/me", {"bio": bio, "tags": tags, "city": city, "languages": ["telugu", "english"], "formats": list(formats),
                               "rate_min": rate[0], "rate_max": rate[1], "engagement_rate": er})
    assert r.status_code == 200, r.text
    for p in platforms:
        h = name.lower().replace(" ", "") + uuid.uuid4().hex[:6]
        assert c.post("/creators/me/socials", {"platform": p, "handle": h, "url": f"https://{p}.com/{h}", "followers": followers}).status_code == 200
    if approve:
        c.post("/verification/request")
        approve_profile(c.profile)
    return c


BRIEF = {"title": "Launch reels for Telugu coding app", "objective": "Drive installs among college students learning to code in Telugu.",
         "category": "technology", "platforms": ["instagram"], "cities": ["hyderabad"], "formats": ["reel"],
         "budget_min": 1_000_000, "budget_max": 3_000_000, "visibility": "public"}


def make_deal():
    """Business + creator with an accepted invitation: returns (business, creator, deal_id)."""
    c = make_creator("Deal Creator " + uuid.uuid4().hex[:4], "Tech", ["technology"], "Hyderabad", ["instagram"])
    b = approved_business()
    brief = b.post("/briefs", BRIEF).json()
    inv = b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile}).json()
    deal = c.post(f"/invitations/{inv['id']}/respond", {"accept": True}).json()["deal_id"]
    return b, c, deal


def future(days=14):
    import datetime
    return (datetime.date.today() + datetime.timedelta(days=days)).isoformat()


def agreed_deal(amount=2_200_000, review_days=5):
    """Deal with accepted terms and one pending milestone: returns (business, creator, deal_id, milestone_id)."""
    b, c, deal = make_deal()
    o = c.post(f"/deals/{deal}/offers", {"amount": amount, "scope": "2 Instagram reels + 3 stories", "due_on": future()}).json()["offers"][0]
    v = b.post(f"/offers/{o['id']}/accept", {"deliverables": "2 reels + 3 stories with #ad disclosure", "review_days": review_days}).json()
    return b, c, deal, v["milestones"][0]["id"]


CAMPAIGN = {"title": "Usability test of Telugu learning app", "objective": "Find onboarding friction for first-time learners in Telangana.",
            "kind": "app_testing", "cities": ["Hyderabad", "Warangal"], "task_spec": "Install the app, finish lesson 1 and answer a 6-question survey.",
            "evidence_spec": "Lesson-complete screenshot and survey answers", "completion_rule": "Installed, lesson 1 completed and survey submitted",
            "target_participants": 4, "incentive_per_participant": 20_000, "lead_fee": 2_000_000, "starts_on": None, "ends_on": None}


def campaign_body(**kw):
    import datetime
    b = dict(CAMPAIGN, starts_on=datetime.date.today().isoformat(), ends_on=(datetime.date.today() + datetime.timedelta(days=21)).isoformat())
    b.update(kw)
    return b


def make_lead(name="Sunita Reddy", lead_type="group", coverage=("hyderabad", "warangal"), capacity=150):
    l = with_role("lead", name)
    assert l.put("/leads/me", {"lead_type": lead_type, "coverage": list(coverage), "capacity": capacity, "experience": "College volunteer network"}).status_code == 200
    return l


def recruiting_campaign(target=4, incentive=20_000, **kw):
    """Published campaign with a selected lead, agreed lead terms and a funded incentive pool."""
    b = approved_business()
    c = b.post("/campaigns", campaign_body(target_participants=target, incentive_per_participant=incentive, **kw)).json()
    b.post(f"/campaigns/{c['id']}/publish")
    l = make_lead()
    l.post(f"/campaigns/{c['id']}/applications", {"plan": "Recruit via college clubs and verify each screenshot personally.", "proposed_fee": 1_500_000})
    app = b.get(f"/campaigns/{c['id']}/applications").json()["items"][0]
    deal = b.post(f"/applications/{app['id']}/select").json()["deal_id"]
    offer = b.get(f"/deals/{deal}").json()["offers"][0]
    b.post(f"/offers/{offer['id']}/accept", {"deliverables": f"Recruit and verify {target} participants"})
    assert b.post(f"/campaigns/{c['id']}/fund-incentives").status_code == 200
    return b, l, c["id"]


def participant(name="Ravi Kumar", city="Hyderabad"):
    p = with_role("participant", name)
    assert p.put("/participants/me", {"city": city, "languages": ["telugu"], "devices": ["android"], "is_adult": True}).status_code == 200
    return p


FEEDBACK = {"rating": 3, "what_worked": "Lessons are clear and in simple Telugu", "what_to_improve": "OTP signup was slow and confusing"}
