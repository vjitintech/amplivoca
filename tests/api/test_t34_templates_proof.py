"""T34: research templates (concept, packaging A/B, taste, price, NPS) and proof of use (receipt/photo upload)."""
import uuid
import httpx
from conftest import API, FEEDBACK, approved_business, campaign_body, participant, recruiting_campaign, with_role
from test_t21_media import img

CONCEPT = {"type": "concept", "brand": "Ragi Crunch Bar", "stimulus": "A ragi and jaggery energy bar for school kids. No refined sugar, ₹30 a bar."}
AB = {"type": "packaging_ab", "brand": "Ragi Crunch Bar", "variant_a_url": "https://example.com/pack-a.png", "variant_b_url": "https://example.com/pack-b.png"}


def run(cid, lead, answer_fn, n, proof=False):
    """n participants join, answer (answer_fn(i, task) -> answers) and are verified by the lead."""
    tasks = []
    for i in range(n):
        p = participant(f"P {uuid.uuid4().hex[:4]}")
        pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
        p.post(f"/participations/{pid}/consent")
        task = next(t for t in p.get("/tasks").json()["items"] if t["campaign_id"] == cid)
        if proof:
            up = httpx.post(f"{API}/participations/{pid}/proof", content=img(color=(i * 7 % 255, 90, 120)), headers={**p._h(), "content-type": "image/jpeg"}, timeout=15)
            assert up.status_code == 200, up.text
        r = p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence=f"Done {uuid.uuid4().hex[:6]}", study_answers=answer_fn(i, task)))
        assert r.status_code == 200, r.text
        assert lead.post(f"/participations/{pid}/verify", {"approve": True}).status_code == 200
        tasks.append(task)
    return tasks


def test_every_template_validates_its_setup():
    b = approved_business()
    for bad in ({"type": "concept", "brand": "Ragi Bar", "stimulus": "too short"},
                {"type": "packaging_ab", "brand": "Ragi Bar", "variant_a_url": "https://x/a.png", "variant_b_url": "https://x/a.png"},
                {"type": "price", "brand": "R"}):
        assert b.post("/campaigns", campaign_body(study=bad)).status_code == 422
    for good in (CONCEPT, AB, {"type": "taste", "brand": "Ragi Bar"}, {"type": "price", "brand": "Ragi Bar"}, {"type": "nps", "brand": "Ragi Bar"}):
        assert b.post("/campaigns", campaign_body(study=good)).status_code == 200
    assert b.post("/campaigns", campaign_body(proof_required="selfie")).status_code == 422


def test_concept_test_shows_concept_and_summarises_answers():
    b, l, cid = recruiting_campaign(target=3, study=CONCEPT)
    tasks = run(cid, l, lambda i, t: {"appeal": 5 - i, "unique": 4, "believe": 3, "intent": 4, "best": f"No sugar {i}", "worst": "Price"}, 3)
    assert tasks[0]["study"]["watch_first"]["note"].startswith("A ragi and jaggery")
    r = b.get(f"/campaigns/{cid}/study").json()
    q = {x["key"]: x for x in r["questions"]}
    assert r["responses"] == 3 and q["appeal"]["average"] == 4.0 and q["appeal"]["top_box_pct"] == 66.7
    assert len(q["best"]["samples"]) == 3 and q["worst"]["kind"] == "text"


def test_packaging_ab_splits_designs_and_compares():
    b, l, cid = recruiting_campaign(target=20, study=AB)
    seen = {}

    def ans(i, t):
        url = t["study"]["watch_first"]["url"]
        seen[url] = seen.get(url, 0) + 1
        a = url.endswith("pack-a.png")
        return {"appeal": 5 if a else 2, "stand_out": 4 if a else 3, "clear": a, "intent": 4 if a else 2}

    run(cid, l, ans, 20)
    assert seen == {AB["variant_a_url"]: 10, AB["variant_b_url"]: 10}
    r = b.get(f"/campaigns/{cid}/study").json()
    assert r["labels"] == ["Design A", "Design B"] and r["groups"] == {"exposed": 10, "control": 10}
    m = {x["key"]: x for x in r["metrics"]}
    assert m["appeal"]["lift_pts"] == 100.0 and m["appeal"]["confidence"] == "95" and "design A" in r["method"]


def test_taste_test_just_right_shares():
    b, l, cid = recruiting_campaign(target=4, study={"type": "taste", "brand": "Ragi Bar"})
    sweet = ["Just right", "Just right", "Too much", "Too little"]
    run(cid, l, lambda i, t: {"liking": 4, "taste": 4, "sweetness": sweet[i], "salt": "Just right", "texture": "Too hard", "intent": 3}, 4)
    q = {x["key"]: x for x in b.get(f"/campaigns/{cid}/study").json()["questions"]}
    opts = {o["option"]: o["pct"] for o in q["sweetness"]["options"]}
    assert opts == {"Too little": 25.0, "Just right": 50.0, "Too much": 25.0}
    assert q["texture"]["options"][2]["pct"] == 100.0


def test_price_check_gives_acceptable_range():
    b, l, cid = recruiting_campaign(target=6, study={"type": "price", "brand": "Ragi Bar"})
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p.post(f"/participations/{pid}/consent")
    bad = p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence="x" * 8, study_answers={"too_cheap": 50, "bargain": 20, "expensive": 40, "too_expensive": 60}))
    assert bad.status_code == 422 and "order" in bad.json()["error"]["message"]
    run(cid, l, lambda i, t: {"too_cheap": 10 + i, "bargain": 20 + i, "expensive": 35 + i, "too_expensive": 50 + i}, 5)
    pr = b.get(f"/campaigns/{cid}/study").json()["extra"]["price_range"]
    assert 10 <= pr["too_cheap_below"] <= pr["optimal"] <= pr["too_expensive_above"] <= 54


def test_nps_score():
    b, l, cid = recruiting_campaign(target=5, study={"type": "nps", "brand": "Ragi Bar"})
    scores = [10, 9, 8, 6, 3]
    run(cid, l, lambda i, t: {"recommend": scores[i], "reason": f"Reason {i}"}, 5)
    n = b.get(f"/campaigns/{cid}/study").json()["extra"]["nps"]
    assert n == {"score": 0, "promoters_pct": 40.0, "passives_pct": 20.0, "detractors_pct": 40.0}


def test_proof_of_use_required_private_and_reuse_flagged():
    b, l, cid = recruiting_campaign(target=4, proof_required="receipt")
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    task = next(t for t in p.get("/tasks").json()["items"] if t["campaign_id"] == cid)
    assert task["proof_required"] == "receipt" and task["participation"]["has_proof"] is False
    h = {**p._h(), "content-type": "image/jpeg"}
    assert httpx.post(f"{API}/participations/{pid}/proof", content=img(), headers=h).status_code == 409  # consent first
    p.post(f"/participations/{pid}/consent")
    r = p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence="Bought at Ratnadeep"))
    assert r.status_code == 422 and "receipt" in r.json()["error"]["message"]
    receipt = img(color=(12, 34, 56))
    assert httpx.post(f"{API}/participations/{pid}/proof", content=b"not an image", headers=h).status_code == 422
    assert httpx.post(f"{API}/participations/{pid}/proof", content=receipt, headers=h).json() == {"has_proof": True, "reused": False}
    assert p.post(f"/participations/{pid}/submit", dict(FEEDBACK, evidence="Bought at Ratnadeep")).json()["status"] == "submitted"
    # visible to participant, lead and brand only; not via the public media URL
    for who, code in ((p, 200), (l, 200), (b, 200), (with_role("business"), 404)):
        assert who.get(f"/participations/{pid}/proof").status_code == code
    assert b.get(f"/participations/{pid}/proof").headers["cache-control"] == "private, no-store"
    rows = l.get(f"/campaigns/{cid}/participations").json()["items"]
    assert rows[0]["has_proof"] is True and rows[0]["proof_reused"] is False
    # someone else uploads the very same receipt: flagged for the lead
    p2 = participant("Second Person")
    pid2 = p2.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p2.post(f"/participations/{pid2}/consent")
    up = httpx.post(f"{API}/participations/{pid2}/proof", content=receipt, headers={**p2._h(), "content-type": "image/jpeg"}).json()
    assert up["reused"] is True
    s = p2.post(f"/participations/{pid2}/submit", dict(FEEDBACK, evidence="Bought at Ratnadeep too")).json()
    assert s["status"] == "flagged" and s["flag"] == "proof_reused"


def test_campaign_without_proof_rejects_upload():
    b, l, cid = recruiting_campaign(target=2)
    p = participant()
    pid = p.post(f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}).json()["id"]
    p.post(f"/participations/{pid}/consent")
    r = httpx.post(f"{API}/participations/{pid}/proof", content=img(), headers={**p._h(), "content-type": "image/jpeg"})
    assert r.status_code == 409
