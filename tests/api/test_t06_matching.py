import uuid
from conftest import BRIEF, approved_business, make_creator, with_role


def setup_market():
    tag = uuid.uuid4().hex[:5]
    perfect = make_creator(f"Perfect {tag}", "Tech reels", ["technology"], "Hyderabad", ["instagram"], er=6.0, rate=(1_500_000, 2_000_000))
    related = make_creator(f"Related {tag}", "Coding", ["coding"], "Hyderabad", ["instagram"], er=3.0, rate=(1_500_000, 2_000_000))
    off = make_creator(f"Off {tag}", "Food", ["food"], "Chennai", ["youtube"], er=3.0, rate=(9_000_000, 9_500_000), formats=("long_video",))
    b = approved_business()
    brief = b.post("/briefs", BRIEF).json()
    return b, brief, perfect, related, off


def test_matches_ranked_with_reasons_and_confidence():
    b, brief, perfect, related, off = setup_market()
    items = b.get(f"/briefs/{brief['id']}/matches").json()["items"]
    ids = [m["creator"]["profile_id"] for m in items]
    assert ids.index(perfect.profile) < ids.index(related.profile) < ids.index(off.profile)
    top = next(m for m in items if m["creator"]["profile_id"] == perfect.profile)
    assert top["score"] == 100 and top["reasons"][0] == "Creates technology content"
    assert top["confidence"] == "low"  # self-declared data cannot be high confidence
    assert len(top["reasons"]) == 3 and len(top["factors"]) == 6
    rel = next(m for m in items if m["creator"]["profile_id"] == related.profile)
    assert any("Related to technology" == f["label"] for f in rel["factors"])


def test_scores_sorted_descending_and_disclaimer_present():
    b, brief, *_ = setup_market()
    body = b.get(f"/briefs/{brief['id']}/matches").json()
    scores = [m["score"] for m in body["items"]]
    assert scores == sorted(scores, reverse=True) and len(scores) <= 20
    assert "not a guarantee" in body["disclaimer"]
    assert abs(sum(body["weights"].values()) - 1.0) < 1e-9


def test_exclusions_remove_creators_with_matching_tags():
    b, brief, perfect, related, off = setup_market()
    ex = b.post("/briefs", dict(BRIEF, exclusions="No food or cooking creators")).json()
    ids = [m["creator"]["profile_id"] for m in b.get(f"/briefs/{ex['id']}/matches").json()["items"]]
    assert off.profile not in ids


def test_only_owner_sees_matches():
    b, brief, *_ = setup_market()
    other = approved_business()
    assert other.get(f"/briefs/{brief['id']}/matches").status_code == 404
    c = with_role("creator")
    assert c.get(f"/briefs/{brief['id']}/matches").status_code == 403
