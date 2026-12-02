import asyncio, json
import websockets
from conftest import API, future, make_deal, with_role

OFFER = {"amount": 2_000_000, "scope": "2 Instagram reels + 3 stories in Telugu", "due_on": None}


def offer(**kw):
    o = dict(OFFER, due_on=future())
    o.update(kw)
    return o


def test_only_parties_can_view_and_chat():
    b, c, deal = make_deal()
    assert b.get(f"/deals/{deal}").json()["you"] == "owner"
    assert c.get(f"/deals/{deal}").json()["you"] == "provider"
    stranger = with_role("business")
    assert stranger.get(f"/deals/{deal}").status_code == 404
    assert stranger.post(f"/deals/{deal}/messages", {"body": "hi"}).status_code == 404


def test_chat_messages_ordered_and_validated():
    b, c, deal = make_deal()
    assert b.post(f"/deals/{deal}/messages", {"body": "Hello Kiran!"}).status_code == 200
    assert c.post(f"/deals/{deal}/messages", {"body": "Hi! Happy to help."}).status_code == 200
    assert c.post(f"/deals/{deal}/messages", {"body": "   "}).status_code == 422
    assert c.post(f"/deals/{deal}/messages", {"body": "x" * 4001}).status_code == 422
    msgs = b.get(f"/deals/{deal}/messages").json()["items"]
    assert [m["body"] for m in msgs] == ["Hello Kiran!", "Hi! Happy to help."]
    deals = c.get("/deals/mine").json()["items"]
    assert next(d for d in deals if d["id"] == deal)["last_message"]["body"] == "Hi! Happy to help."


def test_offer_counter_accept_locks_terms_and_creates_milestone():
    b, c, deal = make_deal()
    v = b.post(f"/deals/{deal}/offers", offer(amount=1_500_000)).json()
    first = v["offers"][0]
    # author cannot accept own offer
    assert b.post(f"/offers/{first['id']}/accept", {"deliverables": "2 reels and 3 stories"}).status_code == 403
    v = c.post(f"/offers/{first['id']}/counter", offer(amount=2_200_000)).json()
    assert [o["status"] for o in v["offers"]] == ["countered", "open"]
    counter = v["offers"][1]
    assert counter["parent_id"] == first["id"]
    v = b.post(f"/offers/{counter['id']}/accept", {"deliverables": "2 reels (30-45s) + 3 stories, Telugu", "usage_rights": "Organic 6 months", "review_days": 5}).json()
    assert v["status"] == "terms_agreed" and v["terms"]["version"] == 1 and v["terms"]["review_days"] == 5
    assert v["milestones"][0]["amount"] == 2_200_000 and v["milestones"][0]["status"] == "pending"
    assert b.post(f"/offers/{counter['id']}/accept", {"deliverables": "again and again"}).status_code == 409


def test_new_offer_supersedes_open_offer_and_reject():
    b, c, deal = make_deal()
    b.post(f"/deals/{deal}/offers", offer())
    v = b.post(f"/deals/{deal}/offers", offer(amount=1_800_000)).json()
    assert [o["status"] for o in v["offers"]] == ["superseded", "open"]
    v = c.post(f"/offers/{v['offers'][1]['id']}/reject").json()
    assert v["offers"][1]["status"] == "rejected" and v["status"] == "negotiating"


def test_offer_validation():
    b, c, deal = make_deal()
    assert b.post(f"/deals/{deal}/offers", offer(amount=0)).status_code == 422
    assert b.post(f"/deals/{deal}/offers", offer(scope="short")).status_code == 422
    assert b.post(f"/deals/{deal}/offers", offer(due_on="2020-01-01")).status_code == 422
    o = b.post(f"/deals/{deal}/offers", offer()).json()["offers"][0]
    assert c.post(f"/offers/{o['id']}/accept", {"deliverables": "short"}).status_code == 422
    assert c.post(f"/offers/{o['id']}/accept", {"deliverables": "two reels and stories", "review_days": 45}).status_code == 422


def test_change_request_creates_new_terms_version():
    b, c, deal = make_deal()
    o = b.post(f"/deals/{deal}/offers", offer()).json()["offers"][0]
    c.post(f"/offers/{o['id']}/accept", {"deliverables": "2 reels and 3 stories"})
    o2 = c.post(f"/deals/{deal}/offers", offer(amount=500_000, scope="Add 1 extra reel for festival week")).json()["offers"][-1]
    v = b.post(f"/offers/{o2['id']}/accept", {"deliverables": "1 extra festival reel"}).json()
    assert v["terms"]["version"] == 2 and len(v["milestones"]) == 2


def test_websocket_streams_live_events_to_parties_only():
    b, c, deal = make_deal()
    ws_url = API.replace("http", "ws") + f"/ws?token={c.token}&deal={deal}"

    async def run():
        async with websockets.connect(ws_url) as ws:
            assert json.loads(await ws.recv())["type"] == "ready"
            await asyncio.get_event_loop().run_in_executor(None, lambda: b.post(f"/deals/{deal}/messages", {"body": "Live hello"}))
            ev = json.loads(await asyncio.wait_for(ws.recv(), 5))
            assert ev["type"] == "message.created" and ev["data"]["body"] == "Live hello"
    asyncio.run(run())

    stranger = with_role("creator")
    async def denied():
        try:
            async with websockets.connect(API.replace("http", "ws") + f"/ws?token={stranger.token}&deal={deal}"):
                return False
        except Exception:
            return True
    assert asyncio.run(denied())
