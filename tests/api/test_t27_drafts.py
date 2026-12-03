"""T27: content drafts approved by the brand before posting, with an ad-disclosure check."""
from conftest import agreed_deal, make_deal


def test_disclosure_check_endpoint():
    b, *_ = agreed_deal()
    assert b.post("/disclosure/check", {"caption": "#ad Loving these snacks"}).json()["disclosure"] == "ok"
    assert b.post("/disclosure/check", {"caption": "Loving these snacks"}).json()["disclosure"] == "missing"
    assert b.post("/disclosure/check", {"caption": "word " * 40 + "#sponsored"}).json()["disclosure"] == "late"


def test_full_draft_cycle_changes_then_approval():
    b, c, deal, _ = agreed_deal()
    assert b.post(f"/deals/{deal}/drafts", {"caption": "#ad hello there"}).status_code == 403
    v1 = c.post(f"/deals/{deal}/drafts", {"caption": "Exam snack hack with Millet Bites!", "preview_url": "https://drive.example/v1"}).json()["items"][0]
    assert v1["version"] == 1 and v1["disclosure"] == "missing" and v1["status"] == "in_review"
    assert c.post(f"/deals/{deal}/drafts", {"caption": "#ad another"}).status_code == 409  # one in review at a time
    r = b.post(f"/drafts/{v1['id']}/review", {"approve": True})
    assert r.status_code == 422 and "ad label" in r.json()["error"]["message"]
    assert b.post(f"/drafts/{v1['id']}/review", {"approve": False}).status_code == 422  # needs a note
    assert b.post(f"/drafts/{v1['id']}/review", {"approve": False, "note": "Add #ad at the start please"}).json()["items"][0]["status"] == "changes_requested"
    v2 = c.post(f"/deals/{deal}/drafts", {"caption": "#ad Exam snack hack with Millet Bites!"}).json()["items"][0]
    assert v2["version"] == 2 and v2["disclosure"] == "ok"
    assert c.post(f"/drafts/{v2['id']}/review", {"approve": True}).status_code == 403
    items = b.post(f"/drafts/{v2['id']}/review", {"approve": True}).json()["items"]
    assert items[0]["status"] == "approved" and items[1]["reviewer_note"] == "Add #ad at the start please"
    assert b.post(f"/drafts/{v2['id']}/review", {"approve": True}).status_code == 409


def test_validation_terms_first_and_privacy():
    b, c, deal = make_deal()
    assert c.post(f"/deals/{deal}/drafts", {"caption": "#ad early draft"}).status_code == 409
    _, c2, deal2, _ = agreed_deal()
    assert c2.post(f"/deals/{deal2}/drafts", {"caption": "#ad"}).status_code == 422
    assert c2.post(f"/deals/{deal2}/drafts", {"caption": "#ad fine caption", "preview_url": "http://insecure"}).status_code == 422
    assert c.get(f"/deals/{deal2}/drafts").status_code == 404
