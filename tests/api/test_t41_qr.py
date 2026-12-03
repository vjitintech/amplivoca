"""T41: offline QR placements — each has its own short link and scan count, tagged as QR for the brand's analytics."""
from conftest import API, agreed_deal, human_click


def tracked():
    b, c, deal, _ = agreed_deal()
    b.post(f"/deals/{deal}/tracking", {"destination_url": "https://milletbites.example/launch?ref=ig"})
    return b, c, deal


def test_placements_need_tracking_brand_only_and_unique_names():
    b, c, deal, _ = agreed_deal()
    r = b.post(f"/deals/{deal}/placements", {"label": "Store counter"})
    assert r.status_code == 409 and "tracked link" in r.json()["error"]["message"]
    b.post(f"/deals/{deal}/tracking", {"destination_url": "https://milletbites.example"})
    assert c.post(f"/deals/{deal}/placements", {"label": "Store counter"}).status_code == 403
    assert b.post(f"/deals/{deal}/placements", {"label": "x"}).status_code == 422
    res = b.post(f"/deals/{deal}/placements", {"label": "Store counter, Ameerpet"}).json()
    p = res["placements"][0]
    assert p["label"] == "Store counter, Ameerpet" and p["path"].startswith("/r/") and p["scans"] == 0
    assert p["slug"] != res["tracking"]["slug"]
    assert b.post(f"/deals/{deal}/placements", {"label": "Store counter, Ameerpet"}).status_code == 409
    assert c.get(f"/deals/{deal}/results").json()["placements"][0]["label"] == "Store counter, Ameerpet"  # creator can see


def test_scans_counted_per_placement_tagged_and_separate_from_link_clicks():
    b, c, deal = tracked()
    res = b.post(f"/deals/{deal}/placements", {"label": "Poster"}).json()
    res = b.post(f"/deals/{deal}/placements", {"label": "Pack insert"}).json()
    poster, pack = res["placements"]
    for i in range(3):
        r = human_click(API + poster["path"], 100 + i)
        assert r.status_code == 302 and r.headers["location"] == "https://milletbites.example/launch?ref=ig&utm_source=amplivoca&utm_medium=qr"
    human_click(API + poster["path"], 100)  # same person again: filtered
    human_click(API + pack["path"], 200)
    link = human_click(API + res["tracking"]["path"], 300)
    assert link.headers["location"] == "https://milletbites.example/launch?ref=ig"  # main link not tagged
    out = b.get(f"/deals/{deal}/results").json()
    got = {p["label"]: (p["scans"], p["filtered"]) for p in out["placements"]}
    assert got == {"Poster": (3, 1), "Pack insert": (1, 0)}
    assert out["qr_scans"] == 4 and out["clicks"] == 1
