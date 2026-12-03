"""T22: every social platform, official brand links, and bio-code ownership checks."""
import re, uuid
import httpx
from conftest import API, ORG, admin, approved_business, make_creator, with_role

ALL = ["instagram", "youtube", "linkedin", "x", "facebook", "threads", "snapchat", "sharechat", "moj", "josh", "pinterest",
       "telegram", "whatsapp_channel", "podcast", "blog", "twitch", "reddit", "other"]


def social(c, platform="instagram", followers=40_000):
    h = "h" + uuid.uuid4().hex[:8]
    r = c.post("/creators/me/socials", {"platform": platform, "handle": h, "url": f"https://example.com/{h}", "followers": followers})
    assert r.status_code == 200, r.text
    return r.json()["id"]


def creator():
    c = with_role("creator")
    assert c.put("/creators/me", {"bio": "Telugu food", "tags": ["telugu food"], "languages": [], "formats": []}).status_code == 200
    return c


def test_every_platform_accepted_and_listed_in_meta():
    c = creator()
    for p in ALL:
        social(c, p)
    m = httpx.get(API + "/meta/categories").json()
    assert m["platforms"] == ALL
    assert "website" in m["brand_links"] and "google_business" in m["brand_links"]


def test_creator_handle_verification_full_flow():
    c = creator()
    sid = social(c)
    r = c.post(f"/creators/me/socials/{sid}/verify-code")
    assert r.status_code == 200
    code = r.json()["code"]
    assert re.fullmatch(r"AMPV-[A-HJ-NP-Z2-9]{5}", code) and code in r.json()["instructions"]
    assert c.post(f"/creators/me/socials/{sid}/verify-code").json()["code"] == code  # same code until used
    assert c.post(f"/creators/me/socials/{sid}/verify-ready").json()["ownership"] == "pending_review"
    a = admin()
    q = a.get("/admin/ownership").json()["items"]
    row = next(x for x in q if x["id"] == sid)
    assert row["code"] == code and row["target"] == "social"
    assert a.post(f"/admin/ownership/{sid}/decide", {"target": "social", "found": True}).json()["ownership"] == "verified"
    s = next(x for x in c.get(f"/creators/{c.profile}").json()["socials"] if x["id"] == sid)
    assert s["ownership"] == "verified" and s["provenance"] == "self_declared"  # ownership ≠ verified follower count
    assert c.post(f"/creators/me/socials/{sid}/verify-code").status_code == 409


def test_not_found_needs_a_reason_and_owner_can_retry_with_new_code():
    c = creator()
    sid = social(c)
    code1 = c.post(f"/creators/me/socials/{sid}/verify-code").json()["code"]
    c.post(f"/creators/me/socials/{sid}/verify-ready")
    a = admin()
    assert a.post(f"/admin/ownership/{sid}/decide", {"target": "social", "found": False}).status_code == 422
    assert a.post(f"/admin/ownership/{sid}/decide", {"target": "social", "found": False, "note": "Code not in bio"}).json()["ownership"] == "failed"
    assert a.post(f"/admin/ownership/{sid}/decide", {"target": "social", "found": True}).status_code == 409
    code2 = c.post(f"/creators/me/socials/{sid}/verify-code").json()["code"]
    assert code2 != code1


def test_ready_needs_code_and_only_owner_can_act():
    c = creator()
    sid = social(c)
    assert c.post(f"/creators/me/socials/{sid}/verify-ready").status_code == 409
    other = creator()
    assert other.post(f"/creators/me/socials/{sid}/verify-code").status_code == 404
    assert with_role("business").get("/admin/ownership").status_code == 403


def test_brand_links_add_verify_and_validation():
    b = with_role("business")
    assert b.get("/organisations/mine/links").status_code == 409  # register first
    b.post("/organisations", ORG)
    assert b.post("/organisations/mine/links", {"kind": "fax", "url": "https://x.com"}).status_code == 422
    assert b.post("/organisations/mine/links", {"kind": "website", "url": "acme.com"}).status_code == 422
    items = b.post("/organisations/mine/links", {"kind": "website", "url": "https://acme.example"}).json()["items"]
    assert b.post("/organisations/mine/links", {"kind": "website", "url": "https://acme.example"}).status_code == 409
    lid = items[0]["id"]
    r = b.post(f"/organisations/mine/links/{lid}/verify-code").json()
    assert "website" in r["instructions"] and "meta" in r["instructions"]
    b.post(f"/organisations/mine/links/{lid}/verify-ready")
    a = admin()
    assert any(x["id"] == lid and x["target"] == "brand_link" for x in a.get("/admin/ownership").json()["items"])
    a.post(f"/admin/ownership/{lid}/decide", {"target": "brand_link", "found": True})
    assert b.get("/organisations/mine/links").json()["items"][0]["ownership"] == "verified"
    b.post("/organisations/mine/links", {"kind": "linkedin", "url": "https://linkedin.com/company/acme"})
    lst = b.get("/organisations/mine/links").json()["items"]
    li = next(x for x in lst if x["kind"] == "linkedin")
    assert b.delete(f"/organisations/mine/links/{li['id']}").status_code == 200
    assert all(x["kind"] != "linkedin" for x in b.get("/organisations/mine/links").json()["items"])


def test_discovery_cards_carry_ownership_and_url():
    tag = uuid.uuid4().hex[:6]
    c = make_creator(f"Hari {tag}", "Tech", ["gadgets"], "hyderabad", ["threads"])
    b = approved_business()
    card = [x for x in b.get(f"/creators?q=Hari {tag}").json()["items"] if x["profile_id"] == c.profile][0]
    assert card["socials"][0]["platform"] == "threads" and card["socials"][0]["ownership"] == "unverified" and card["socials"][0]["url"].startswith("https://")
