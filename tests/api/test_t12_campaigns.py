from conftest import approved_business, campaign_body, make_lead, with_role

PLAN = "Recruit via 3 engineering college clubs; daily check-ins; verify screenshots before submission."


def published(**kw):
    b = approved_business()
    c = b.post("/campaigns", campaign_body(**kw)).json()
    assert b.post(f"/campaigns/{c['id']}/publish").json()["status"] == "published"
    return b, c


def test_campaign_requires_every_rule_and_verified_owner():
    assert with_role("business").post("/campaigns", campaign_body()).status_code == 403
    b = approved_business()
    r = b.post("/campaigns", campaign_body(task_spec="x", completion_rule="", target_participants=0, kind="spam", ends_on="2000-01-01"))
    msg = r.json()["error"]["message"]
    assert r.status_code == 422 and all(k in msg for k in ["task", "completed participant", "Target", "campaign type", "Dates"])


def test_campaign_budget_three_lines():
    b = approved_business()
    c = b.post("/campaigns", campaign_body()).json()
    assert c["status"] == "draft" and c["cities"] == ["hyderabad", "warangal"]
    bud = c["budget"]
    assert (bud["lead_compensation"], bud["participant_incentives"], bud["platform_fee"], bud["gst"], bud["total"]) == (2_000_000, 80_000, 208_000, 37_440, 2_325_440)
    p = b.get("/campaigns/budget-preview", params={"lead_fee": 2_000_000, "incentive": 20_000, "participants": 4}).json()
    assert p["total"] == 2_325_440


def test_drafts_hidden_from_leads_and_publish_once():
    b = approved_business()
    c = b.post("/campaigns", campaign_body()).json()
    l = make_lead()
    assert l.get(f"/campaigns/{c['id']}").status_code == 404
    b.post(f"/campaigns/{c['id']}/publish")
    assert b.post(f"/campaigns/{c['id']}/publish").status_code == 409
    assert any(x["id"] == c["id"] for x in l.get("/campaigns").json()["items"])


def test_lead_application_rules():
    b, c = published(lead_type_required="group")
    assert with_role("lead").post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1}).status_code == 409  # no lead profile
    assert make_lead(lead_type="individual").post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1_800_000}).status_code == 403
    l = make_lead()
    assert l.post(f"/campaigns/{c['id']}/applications", {"plan": "short", "proposed_fee": 1}).status_code == 422
    assert l.post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1_800_000}).status_code == 200
    assert l.post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1_800_000}).status_code == 409
    assert l.get(f"/campaigns/{c['id']}").json()["my_application"] == "applied"


def test_applications_ranked_and_selection_opens_deal():
    b, c = published()
    strong = make_lead("Strong Lead", coverage=("hyderabad", "warangal"), capacity=200)
    weak = make_lead("Weak Lead", lead_type="individual", coverage=("pune",), capacity=2)
    strong.post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1_800_000})
    weak.post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 900_000})
    assert weak.get(f"/campaigns/{c['id']}/applications").status_code == 404  # only owner sees applications
    apps = b.get(f"/campaigns/{c['id']}/applications").json()["items"]
    assert [a["name"] for a in apps] == ["Strong Lead", "Weak Lead"] and apps[0]["score"] > apps[1]["score"]
    r = b.post(f"/applications/{apps[0]['id']}/select").json()
    assert r["status"] == "lead_selected" and r["deal_id"]
    apps = b.get(f"/campaigns/{c['id']}/applications").json()["items"]
    assert [a["status"] for a in apps] == ["selected", "rejected"]
    deal = strong.get(f"/deals/{r['deal_id']}").json()
    assert deal["division"] == "b" and deal["offers"][0]["amount"] == 1_800_000 and deal["offers"][0]["status"] == "open"
    assert b.post(f"/applications/{apps[1]['id']}/select").status_code == 409


def test_campaign_lead_fee_uses_campaign_fee_rate():
    b, c = published(platform_fee_bps=800)
    l = make_lead()
    l.post(f"/campaigns/{c['id']}/applications", {"plan": PLAN, "proposed_fee": 1_000_000})
    app = b.get(f"/campaigns/{c['id']}/applications").json()["items"][0]
    deal = b.post(f"/applications/{app['id']}/select").json()["deal_id"]
    offer = b.get(f"/deals/{deal}").json()["offers"][0]
    v = b.post(f"/offers/{offer['id']}/accept", {"deliverables": "Recruit and verify 4 participants"}).json()
    mid = v["milestones"][0]["id"]
    b.post(f"/milestones/{mid}/fund")
    m = b.get(f"/milestones/{mid}/money").json()
    assert m["fee_bps"] == 800 and m["platform_fee"] == 80_000
