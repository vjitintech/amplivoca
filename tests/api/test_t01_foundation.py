def test_health_reports_database_ok(anon):
    r = anon.get("/health")
    assert r.status_code == 200
    body = r.json()
    assert body["status"] == "ok" and body["database"] == "ok" and body["service"] == "ubgm-api"


def test_security_headers_present(anon):
    r = anon.get("/health")
    assert r.headers["x-content-type-options"] == "nosniff"
    assert r.headers["referrer-policy"] == "strict-origin-when-cross-origin"


def test_fee_preview_three_lines(anon):
    r = anon.get("/fees/preview", params={"amount": 1_000_000, "fee_bps": 1000})
    assert r.status_code == 200
    b = r.json()
    assert (b["base"], b["platform_fee"], b["gst"], b["total_charged"]) == (1_000_000, 100_000, 18_000, 1_118_000)
    assert b["display"]["total_charged"] == "₹11,180"


def test_fee_preview_rejects_out_of_range_fee(anon):
    r = anon.get("/fees/preview", params={"amount": 1000, "fee_bps": 5000})
    assert r.status_code == 422
    assert r.json()["error"]["code"] == "validation_failed"


def test_fee_preview_rejects_negative_amount(anon):
    r = anon.get("/fees/preview", params={"amount": -5})
    assert r.status_code == 422


def test_unknown_route_404(anon):
    assert anon.get("/does-not-exist").status_code == 404


def test_cors_allows_frontend_origin(anon):
    import httpx
    from conftest import API
    r = httpx.options(API + "/health", headers={"origin": "http://localhost:3000", "access-control-request-method": "GET"})
    assert r.headers.get("access-control-allow-origin") == "http://localhost:3000"
