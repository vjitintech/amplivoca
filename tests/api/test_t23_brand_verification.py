"""T23: brand document checklist, admin stage board, 4-monthly re-checks, public brand profile."""
import datetime, subprocess, uuid
from conftest import ORG, BRIEF, admin, approve_profile, complete_checklist, make_creator, with_role

DB = ["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-qtAc"]


def sql(q):
    return subprocess.run(DB + [q], capture_output=True, text=True, check=True).stdout.strip()


def brand(org=None, **kw):
    b = with_role("business", "Neha Founder")
    body = dict(ORG, legal_name=org or f"Millet Bites {uuid.uuid4().hex[:5]} Pvt Ltd", **kw)
    assert b.post("/organisations", body).status_code == 200
    return b


def board_row(a, b):
    return next(x for x in a.get("/admin/brands").json()["items"] if x["profile_id"] == b.profile)


def test_checklist_fits_entity_type_and_is_created_on_registration():
    a = admin()
    company = brand()
    items = [i["item"] for i in a.get(f"/admin/brands/{board_row(a, company)['org_id']}").json()["checklist"]]
    assert items[0] == "incorporation" and {"gst", "udyam", "authorised_person", "bank_account", "email", "website"} <= set(items)
    solo = brand(entity_type="proprietorship", cin=None)
    items = [i["item"] for i in a.get(f"/admin/brands/{board_row(a, solo)['org_id']}").json()["checklist"]]
    assert "shop_establishment" in items and "incorporation" not in items
    row = board_row(a, company)
    assert row["stage"] == "submitted" and row["checked"] == 0 and row["total"] == len(items) + 1  # company has one more item than proprietorship


def test_cannot_approve_until_every_item_reviewed_and_stage_moves():
    a = admin()
    b = brand()
    org = board_row(a, b)["org_id"]
    case = next(c for c in a.get("/admin/verifications?status=pending").json()["items"] if c["profile_id"] == b.profile)
    r = a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "approve"})
    assert r.status_code == 422 and "still pending" in r.json()["error"]["message"]
    assert a.put(f"/admin/brands/{org}/items/gst", {"status": "verified", "note": "Active on GST portal"}).status_code == 200
    assert board_row(a, b)["stage"] == "under_review"
    assert a.put(f"/admin/brands/{org}/items/gst", {"status": "maybe"}).status_code == 422
    assert a.put(f"/admin/brands/{org}/items/tax_id", {"status": "verified"}).status_code == 422  # not for Indian companies
    complete_checklist(b.profile)
    a.put(f"/admin/brands/{org}/items/dpiit", {"status": "not_applicable"})
    assert a.post(f"/admin/verifications/{case['id']}/decide", {"decision": "approve"}).status_code == 200
    row = board_row(a, b)
    assert row["stage"] == "approved"
    nxt = datetime.date.fromisoformat(row["next_check_on"])
    assert 118 <= (nxt - datetime.date.today()).days <= 124  # 4 months


def test_public_brand_profile_shows_only_verified_items_and_hides_private_data():
    a = admin()
    b = brand(gstin="36ABCDE1234F1Z5")
    b.put("/organisations/mine/profile", {"about": "Baked millet snacks for students.", "website": "https://milletbites.example",
                                          "city": "Hyderabad", "founded_year": 2022, "contact_email": "milletbites@gmail.com"})
    org = board_row(a, b)["org_id"]
    a.put(f"/admin/brands/{org}/items/gst", {"status": "verified", "note": "secret reviewer note"})
    a.put(f"/admin/brands/{org}/items/bank_account", {"status": "verified"})
    a.put(f"/admin/brands/{org}/items/pan", {"status": "not_provided"})
    creator = with_role("creator")
    p = creator.get(f"/brands/{b.profile}").json()
    assert p["about"].startswith("Baked millet") and p["founded_year"] == 2022 and p["website"] == "https://milletbites.example"
    labels = [i["label"] for i in p["verified_items"]]
    assert labels == ["GST registration"]  # bank never public; PAN not verified
    assert p["gstin_masked"].endswith("1Z5") and "36ABCDE" not in p["gstin_masked"]
    body = str(p)
    assert "secret reviewer note" not in body and "milletbites@gmail.com" not in body and "ABCDE1234F" not in body


def test_profile_validation_allows_gmail():
    b = brand()
    assert b.put("/organisations/mine/profile", {"contact_email": "owner@gmail.com"}).status_code == 200
    assert b.put("/organisations/mine/profile", {"contact_email": "not-an-email"}).status_code == 422
    assert b.put("/organisations/mine/profile", {"website": "milletbites.com"}).status_code == 422
    assert b.put("/organisations/mine/profile", {"founded_year": 1500}).status_code == 422


def test_overdue_recheck_pauses_new_briefs_until_admin_records_it():
    a = admin()
    b = brand()
    approve_profile(b.profile)
    assert b.post("/briefs", BRIEF).status_code == 200
    org = board_row(a, b)["org_id"]
    sql(f"UPDATE organisation SET next_check_on = current_date - 1 WHERE id = '{org}'")
    assert board_row(a, b)["stage"] == "recheck_due"
    r = b.post("/briefs", BRIEF)
    assert r.status_code == 403 and "4-monthly re-verification is overdue" in r.json()["error"]["message"]
    acts = [x["label"] for x in b.get("/dashboard").json()["actions"]]
    assert any("Re-verification overdue" in x for x in acts)
    nxt = a.post(f"/admin/brands/{org}/recheck").json()["next_check_on"]
    assert datetime.date.fromisoformat(nxt) > datetime.date.today()
    assert b.post("/briefs", BRIEF).status_code == 200


def test_due_soon_reminder_and_recheck_only_for_approved():
    a = admin()
    b = brand()
    org = board_row(a, b)["org_id"]
    assert a.post(f"/admin/brands/{org}/recheck").status_code == 409
    approve_profile(b.profile)
    sql(f"UPDATE organisation SET next_check_on = current_date + 10 WHERE id = '{org}'")
    assert any("Re-verification due on" in x["label"] for x in b.get("/dashboard").json()["actions"])
    assert b.get("/organisations/mine").json()["brand_profile"]["recheck"] == "due_soon"


def test_invitation_links_to_brand_profile_and_board_is_admin_only():
    tag = uuid.uuid4().hex[:6]
    c = make_creator(f"Asha {tag}", "Food", ["snacks"], "hyderabad", ["instagram"])
    b = brand()
    approve_profile(b.profile)
    brief = b.post("/briefs", BRIEF).json()
    b.post(f"/briefs/{brief['id']}/invitations", {"creator_profile": c.profile, "message": "Hi"})
    inv = c.get("/invitations/mine").json()["items"][0]
    assert inv["from_profile"] == b.profile
    assert c.get("/admin/brands").status_code == 403
    assert b.put(f"/admin/brands/{board_row(admin(), b)['org_id']}/items/gst", {"status": "verified"}).status_code == 403
