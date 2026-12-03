"""T35: risky-claim pre-check on drafts (brand must confirm proof for high-risk claims) and post-live checks."""
import datetime
from conftest import agreed_deal, with_role

CAP = "#ad Exam-week snack hack with Millet Bites!"


def approved(caption=CAP):
    b, c, deal, _ = agreed_deal()
    d = c.post(f"/deals/{deal}/drafts", {"caption": caption}).json()["items"][0]
    assert b.post(f"/drafts/{d['id']}/review", {"approve": True}).status_code == 200
    return b, c, deal


def days_ago(n):
    return (datetime.date.today() - datetime.timedelta(days=n)).isoformat()


def test_live_check_reports_claims():
    b, *_ = agreed_deal()
    r = b.post("/disclosure/check", {"caption": "#ad This tea cures diabetes. India's best!"}).json()
    cats = {f["category"]: f["severity"] for f in r["claims"]}
    assert cats["Medical or health promise"] == "high" and cats["Unproven superlative"] == "medium" and r["needs_proof"] is True
    clean = b.post("/disclosure/check", {"caption": "#ad My favourite crunchy snack this week"}).json()
    assert clean["claims"] == [] and clean["needs_proof"] is False


def test_high_risk_claim_needs_brand_proof_confirmation():
    b, c, deal, _ = agreed_deal()
    d = c.post(f"/deals/{deal}/drafts", {"caption": "#ad Guaranteed returns of 20% with this app — risk-free!"}).json()["items"][0]
    assert d["needs_proof"] is True and len(d["claims"]) >= 2
    r = b.post(f"/drafts/{d['id']}/review", {"approve": True})
    assert r.status_code == 422 and "proof" in r.json()["error"]["message"]
    ok = b.post(f"/drafts/{d['id']}/review", {"approve": True, "claims_ack": True}).json()["items"][0]
    assert ok["status"] == "approved" and ok["claims_ack"] is True


def test_medium_flags_do_not_block_approval():
    b, c, deal, _ = agreed_deal()
    d = c.post(f"/deals/{deal}/drafts", {"caption": "#ad 100% natural ragi bar, honestly better than my old snack"}).json()["items"][0]
    assert d["needs_proof"] is False and len(d["claims"]) == 2
    assert b.post(f"/drafts/{d['id']}/review", {"approve": True}).json()["items"][0]["claims_ack"] is False


def test_live_post_needs_approved_draft_and_label():
    b, c, deal, _ = agreed_deal()
    r = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP})
    assert r.status_code == 409 and "approved" in r.json()["error"]["message"]
    b, c, deal = approved()
    assert b.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP}).status_code == 403
    assert c.post(f"/deals/{deal}/live-posts", {"url": "instagram.com/p/abc", "caption": CAP}).status_code == 422
    r = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": "Exam-week snack hack with Millet Bites!"})
    assert r.status_code == 422 and "ad label" in r.json()["error"]["message"]
    assert c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP, "keep_days": 0}).status_code == 422
    assert c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP, "posted_on": days_ago(40)}).status_code == 422
    p = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP, "keep_days": 30}).json()["items"][0]
    assert p["status"] == "live" and p["keep_days"] == 30 and p["days_left"] == 30 and p["period_over"] is False
    assert c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/abc", "caption": CAP}).status_code == 409


def test_brand_checks_until_period_ends_then_kept_up():
    b, c, deal = approved()
    p = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/old", "caption": CAP, "posted_on": days_ago(10), "keep_days": 7}).json()["items"][0]
    assert p["period_over"] is True
    assert c.post(f"/live-posts/{p['id']}/check", {"still_up": True}).status_code == 403
    done = b.post(f"/live-posts/{p['id']}/check", {"still_up": True}).json()["items"][0]
    assert done["status"] == "kept_up" and done["checks"] == 1
    assert b.post(f"/live-posts/{p['id']}/check", {"still_up": True}).status_code == 409
    fresh = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/new", "caption": CAP, "keep_days": 30}).json()["items"][0]
    mid = b.post(f"/live-posts/{fresh['id']}/check", {"still_up": True}).json()["items"][0]
    assert mid["status"] == "live" and mid["last_still_up"] is True


def test_taken_down_early_is_recorded_and_lowers_creator_trust():
    b, c, deal = approved()
    before = next(x for x in b.get(f"/trust/{c.profile}").json()["parts"] if x["key"] == "reliability")["points"]
    p = c.post(f"/deals/{deal}/live-posts", {"url": "https://instagram.com/p/gone", "caption": CAP, "keep_days": 30}).json()["items"][0]
    assert b.post(f"/live-posts/{p['id']}/check", {"still_up": False}).status_code == 422  # needs a note
    r = b.post(f"/live-posts/{p['id']}/check", {"still_up": False, "note": "Post deleted after 3 days"}).json()["items"][0]
    assert r["status"] == "taken_down"
    after = next(x for x in b.get(f"/trust/{c.profile}").json()["parts"] if x["key"] == "reliability")["points"]
    assert after < before
    assert with_role("business").get(f"/deals/{deal}/live-posts").status_code == 404
