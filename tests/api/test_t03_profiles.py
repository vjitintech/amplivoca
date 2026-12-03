from conftest import with_role, Client


CREATOR = {"bio": "I review budget smartphones and teach coding in Telugu", "tags": ["Technology", "coding", "coding"],
           "languages": ["Telugu", "English"], "city": "Hyderabad", "state": "Telangana", "formats": ["reel", "long_video"],
           "rate_min": 1_000_000, "rate_max": 3_000_000, "engagement_rate": 4.2}


def creator():
    c = with_role("creator", "Kiran Tech")
    r = c.put("/creators/me", CREATOR)
    assert r.status_code == 200, r.text
    return c, r.json()


def test_creator_profile_saved_and_normalised():
    c, b = creator()
    assert sorted(b["tags"]) == ["coding", "technology"]  # lower-cased, de-duplicated (T20: writer's order kept)
    assert b["languages"] == ["english", "telugu"] and b["engagement_rate"] == 4.2
    assert b["verification_status"] == "pending" and b["socials"] == []


def test_creator_endpoints_need_creator_role():
    b = with_role("business")
    assert b.put("/creators/me", CREATOR).status_code == 403


def test_invalid_rate_range_rejected():
    c = with_role("creator")
    bad = dict(CREATOR, rate_min=500, rate_max=100)
    assert c.put("/creators/me", bad).status_code == 422
    assert c.put("/creators/me", dict(CREATOR, engagement_rate=150)).status_code == 422
    assert c.put("/creators/me", dict(CREATOR, formats=["hologram"])).status_code == 422


def test_social_requires_profile_first():
    c = with_role("creator")
    r = c.post("/creators/me/socials", {"platform": "instagram", "handle": "x", "url": "https://x", "followers": 5})
    assert r.status_code == 409


def test_social_band_and_provenance():
    c, _ = creator()
    import uuid
    h = "kiran" + uuid.uuid4().hex[:6]
    r = c.post("/creators/me/socials", {"platform": "Instagram", "handle": "@" + h.upper(), "url": "https://instagram.com/" + h, "followers": 125_000})
    assert r.status_code == 200, r.text
    b = r.json()
    assert b["band"] == "mid" and b["provenance"] == "self_declared" and b["handle"] == h
    r2 = c.post("/creators/me/socials", {"platform": "youtube", "handle": h, "url": "https://youtube.com/@" + h, "followers": 9_000})
    assert r2.json()["band"] == "nano"
    prof = c.get("/creators/me").json()
    assert [s["followers"] for s in prof["socials"]] == [125_000, 9_000]  # per platform, never summed


def test_duplicate_handle_on_same_platform_rejected():
    c1, _ = creator()
    c2, _ = creator()
    body = {"platform": "x", "handle": "samehandle_t03", "url": "https://x.com/s", "followers": 10}
    assert c1.post("/creators/me/socials", body).status_code == 200
    assert c2.post("/creators/me/socials", body).status_code == 409


def test_social_validation():
    c, _ = creator()
    assert c.post("/creators/me/socials", {"platform": "myspace", "handle": "a", "url": "https://a", "followers": 1}).status_code == 422
    assert c.post("/creators/me/socials", {"platform": "x", "handle": "a1", "url": "ftp://a", "followers": 1}).status_code == 422
    assert c.post("/creators/me/socials", {"platform": "x", "handle": "a2", "url": "https://a", "followers": -1}).status_code == 422


def test_public_creator_view_needs_auth():
    c, b = creator()
    assert Client().get(f"/creators/{b['profile_id']}").status_code == 401
    assert c.get(f"/creators/{b['profile_id']}").json()["display_name"] == "Kiran Tech"


def test_tag_suggestions():
    c = with_role("creator")
    r = c.post("/ai/suggest-tags", {"text": "Fitness and yoga tips, healthy recipes"})
    assert r.status_code == 200
    assert r.json()["tags"][0] == "health" and "food" in r.json()["tags"]


def test_lead_profile_rules():
    l = with_role("lead")
    assert l.put("/leads/me", {"lead_type": "agency", "coverage": [], "capacity": 10}).status_code == 422
    assert l.put("/leads/me", {"lead_type": "robot", "coverage": ["a"], "capacity": 10}).status_code == 422
    r = l.put("/leads/me", {"lead_type": "group", "coverage": ["Hyderabad", "Vijayawada"], "capacity": 200, "experience": "College volunteer network"})
    assert r.status_code == 200 and r.json()["coverage"] == ["hyderabad", "vijayawada"]


def test_participant_must_be_adult_and_is_auto_approved():
    p = with_role("participant")
    assert p.put("/participants/me", {"city": "Hyderabad", "is_adult": False}).status_code == 403
    r = p.put("/participants/me", {"city": "Hyderabad", "languages": ["Telugu"], "devices": ["Android"], "is_adult": True})
    assert r.status_code == 200 and r.json()["city"] == "hyderabad"
    assert p.get("/me/active").json()["verification_status"] == "approved"
