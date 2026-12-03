"""T21: profile photos and brand logos."""
import io, uuid
import httpx
from PIL import Image
from conftest import API, ORG, approved_business, make_creator, with_role


def img(fmt="JPEG", size=(256, 256), color=(240, 110, 90)):
    b = io.BytesIO()
    Image.new("RGB", size, color).save(b, fmt)
    return b.getvalue()


def upload(c, kind, data, ctype="image/jpeg"):
    return httpx.post(f"{API}/media/{kind}", content=data, headers={**c._h(), "content-type": ctype}, timeout=15)


def test_avatar_upload_served_and_shown_everywhere():
    tag = uuid.uuid4().hex[:6]
    c = make_creator(f"Pooja {tag}", "Travel vlogs", ["budget travel"], "goa", ["instagram"])
    r = upload(c, "avatar", img())
    assert r.status_code == 200, r.text
    url = r.json()["url"]
    got = httpx.get(API + url)
    assert got.status_code == 200 and got.headers["content-type"] == "image/jpeg"
    assert "immutable" in got.headers["cache-control"] and got.headers["x-content-type-options"] == "nosniff"
    assert c.get("/me").json()["account"]["avatar_url"] == url
    assert c.get(f"/creators/{c.profile}").json()["avatar_url"] == url
    b = approved_business()
    card = [x for x in b.get(f"/creators?q=Pooja {tag}").json()["items"] if x["profile_id"] == c.profile][0]
    assert card["avatar_url"] == url


def test_png_and_webp_accepted_type_from_bytes_not_header():
    c = with_role("creator")
    assert upload(c, "avatar", img("PNG"), "image/jpeg").status_code == 200
    r = upload(c, "avatar", img("WEBP"), "image/png")
    assert r.status_code == 200
    assert httpx.get(API + r.json()["url"]).headers["content-type"] == "image/webp"


def test_rejects_non_images_oversize_and_empty():
    c = with_role("creator")
    r = upload(c, "avatar", b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'/>", "image/svg+xml")
    assert r.status_code == 422 and "JPEG, PNG or WebP" in r.json()["error"]["message"]
    big = b"\xff\xd8\xff" + b"0" * (401 * 1024)
    r = upload(c, "avatar", big)
    assert r.status_code == 422 and "too large" in r.json()["error"]["message"]
    assert upload(c, "avatar", b"").status_code == 422


def test_avatar_requires_sign_in():
    r = httpx.post(f"{API}/media/avatar", content=img(), headers={"content-type": "image/jpeg"})
    assert r.status_code == 401


def test_logo_needs_business_with_organisation():
    b = with_role("business")
    r = upload(b, "logo", img(size=(400, 200)))
    assert r.status_code == 409 and "Register your organisation" in r.json()["error"]["message"]
    b.post("/organisations", ORG)
    r = upload(b, "logo", img(size=(400, 200)))
    assert r.status_code == 200
    assert b.get("/organisations/mine").json()["organisation"]["logo_url"] == r.json()["url"]
    creator = with_role("creator")
    assert upload(creator, "logo", img()).status_code == 403


def test_unknown_media_404():
    assert httpx.get(f"{API}/media/{uuid.uuid4()}").status_code == 404
