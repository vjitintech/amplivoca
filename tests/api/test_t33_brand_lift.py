"""T33: brand lift studies (exposed vs control groups) and cost per verified customer on Pulse campaigns."""
import uuid
from conftest import FEEDBACK, approved_business, campaign_body, participant, recruiting_campaign, with_role

STUDY = {"type": "brand_lift", "brand": "Millet Bites", "exposure_url": "https://instagram.com/p/millet-reel", "exposure_note": "Watch Kiran's 30-second reel."}


def join(cid, answers=None, verify=True, lead=None):
    p = participant(f"P {uuid.uuid4().hex[:4]}")
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p.post(f"/participations/{pid}/consent")
    task = next(t for t in p.get("/tasks").json()["items"] if t["campaign_id"] == cid)
    if answers is not None:
        a = answers(task["study"]["watch_first"] is not None)
        r = p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence=f"Survey done {uuid.uuid4().hex[:6]}", study_answers=a))
        assert r.status_code == 200, r.text
        if verify:
            assert lead.post(f"/participations/{pid}/verify", {"approve": True}).status_code == 200
    return p, pid, task


def test_study_config_validated_at_creation():
    b = approved_business()
    r = b.post("/campaigns", campaign_body(study={"type": "brand_lift", "brand": "Millet Bites"}))
    assert r.status_code == 422 and "link" in r.json()["error"]["message"]
    assert b.post("/campaigns", campaign_body(study={"type": "horoscope", "brand": "X Y"})).status_code == 422
    c = b.post("/campaigns", campaign_body(study=STUDY)).json()
    assert b.get(f"/campaigns/{c['id']}/study").json()["study"]["brand"] == "Millet Bites"


def test_groups_balanced_only_exposed_see_content_and_group_name_hidden():
    b, l, cid = recruiting_campaign(target=6, study=STUDY)
    seen = []
    for _ in range(6):
        _, _, task = join(cid)
        st = task["study"]
        assert "arm" not in st and len(st["questions"]) == 4 and "Millet Bites" in st["questions"][0]["text"]
        seen.append(st["watch_first"] is not None)
        if st["watch_first"]:
            assert st["watch_first"]["url"] == STUDY["exposure_url"]
    assert seen.count(True) == 3 and seen.count(False) == 3


def test_submission_requires_valid_study_answers():
    b, l, cid = recruiting_campaign(target=2, study=STUDY)
    p, pid, _ = join(cid)
    base = dict(FEEDBACK, evidence="Survey done abc123")
    r = p.post(f"/participations/{pid}/submit", base)
    assert r.status_code == 422 and "study questions" in r.json()["error"]["message"]
    r = p.post(f"/participations/{pid}/submit", dict(base, study_answers={"aware": True, "recall": True, "favourable": 9, "intent": 3}))
    assert r.status_code == 422
    r = p.post(f"/participations/{pid}/submit", dict(base, study_answers={"aware": True, "recall": True, "favourable": 4, "intent": 3}))
    assert r.json()["status"] == "submitted"


def test_lift_report_counts_verified_answers_and_cost_per_verified_customer():
    b, l, cid = recruiting_campaign(target=26, incentive=20_000, study=STUDY)
    n = {"exposed": 0, "control": 0}

    def answers(exposed):
        k = "exposed" if exposed else "control"
        n[k] += 1
        if exposed:
            return {"aware": True, "recall": n[k] <= 9, "favourable": 5, "intent": 4 if n[k] <= 8 else 2}
        return {"aware": n[k] <= 3, "recall": n[k] <= 1, "favourable": 4 if n[k] <= 6 else 3, "intent": 4 if n[k] <= 3 else 2}

    for _ in range(24):
        join(cid, answers, lead=l)
    join(cid, answers, verify=False, lead=l)  # submitted but not yet quality-checked: not counted
    r = b.get(f"/campaigns/{cid}/study").json()
    assert r["groups"]["exposed"] + r["groups"]["control"] == 24 and abs(r["groups"]["exposed"] - r["groups"]["control"]) <= 1
    m = {x["key"]: x for x in r["metrics"]}
    assert m["aware"]["exposed_pct"] == 100.0 and m["aware"]["lift_pts"] > 50 and m["aware"]["confidence"] == "95"
    assert m["intent"]["measure"] == "answered 4 or 5" and m["intent"]["lift_pts"] > 0
    assert m["favourable"]["confidence"] in ("95", "90", "not_significant")
    assert "random" in r["method"]
    c = r["cost"]
    assert c["verified_customers"] == 24 and c["spend"] == 24 * 20_000 and c["cost_per_verified"] == 20_000
    assert l.get(f"/campaigns/{cid}/study").status_code == 200
    assert with_role("business").get(f"/campaigns/{cid}/study").status_code == 404


def test_campaign_without_study_still_reports_cost_per_verified():
    b, l, cid = recruiting_campaign(target=2)
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p.post(f"/participations/{pid}/consent")
    task = next(t for t in p.get("/tasks").json()["items"] if t["campaign_id"] == cid)
    assert task["study"] is None
    p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence="Lesson done xyz"))
    l.post(f"/participations/{pid}/verify", {"approve": True})
    r = b.get(f"/campaigns/{cid}/study").json()
    assert r["study"] is None and r["cost"]["verified_customers"] == 1 and r["cost"]["cost_per_verified"] == 20_000
