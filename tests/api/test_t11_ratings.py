import uuid
from conftest import agreed_deal, with_role


def completed():
    b, c, deal, mid = agreed_deal(800_000)
    b.post(f"/milestones/{mid}/fund")
    c.post(f"/milestones/{mid}/evidence", {"description": "All deliverables published with disclosure", "url": f"https://x.com/{uuid.uuid4().hex[:6]}"})
    b.post(f"/milestones/{mid}/approve")
    return b, c, deal


def test_rating_only_after_completion():
    b, c, deal, mid = agreed_deal()
    r = b.post(f"/deals/{deal}/ratings", {"score": 5})
    assert r.status_code == 409 and "completed" in r.json()["error"]["message"]


def test_both_parties_rate_once_and_reputation_updates():
    b, c, deal = completed()
    assert b.post(f"/deals/{deal}/ratings", {"score": 6}).status_code == 422
    v = b.post(f"/deals/{deal}/ratings", {"score": 5, "comment": "Delivered early and the reels performed well."}).json()
    assert len(v["ratings"]) == 1
    assert b.post(f"/deals/{deal}/ratings", {"score": 1}).status_code == 409
    c.post(f"/deals/{deal}/ratings", {"score": 4, "comment": "Clear brief, quick approval."})
    rep = b.get(f"/profiles/{c.profile}/reputation").json()
    assert rep["rating"] == {"average": 5.0, "count": 1} and rep["deals"]["completed"] == 1 and rep["completion_rate"] == 100
    assert rep["recent"][0]["comment"].startswith("Delivered early")
    assert c.get(f"/creators/{c.profile}").json()["rating"]["count"] == 1


def test_strangers_cannot_rate():
    b, c, deal = completed()
    assert with_role("business").post(f"/deals/{deal}/ratings", {"score": 1}).status_code == 404
