"""UI journeys per task, run with Playwright (headless Chrome). Prints one JSON line of results."""
import re
import httpx
import json, sys, time, traceback, uuid
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

def human_click(url, n=0):
    ua = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Mobile Safari/537.36"
    return httpx.get(url, follow_redirects=False, headers={"user-agent": ua, "x-forwarded-for": f"10.2.{n // 250}.{n % 250 + 1}"}, timeout=15)

WEB = "http://127.0.0.1:3000"
API = "http://127.0.0.1:8080/api/v1"
JOURNEYS = []


def journey(task, name):
    def deco(fn):
        JOURNEYS.append((task, name, fn))
        return fn
    return deco


class Shots:
    def __init__(self, page, outdir, task, prefix):
        self.page, self.outdir, self.task, self.prefix, self.items = page, outdir, task, prefix, []

    def snap(self, caption, full=False):
        self.page.wait_for_timeout(450)  # let animations settle
        fn = self.outdir / f"{self.prefix}-{len(self.items)+1:02d}.png"
        self.page.screenshot(path=str(fn), full_page=full)
        self.items.append({"file": str(fn), "caption": caption})


def ui_login(page, phone, name="Test User"):
    page.goto(f"{WEB}/login")
    page.get_by_label("Mobile number").fill(phone)
    page.get_by_role("button", name="Send code").click()
    code = page.get_by_test_id("dev-code").inner_text().strip()
    page.get_by_label("6-digit code").fill(code)
    if page.get_by_label("Your name").count():
        page.get_by_label("Your name").fill(name)
    page.get_by_role("button", name="Verify and continue").click()


def phone():
    return "+9197" + str(uuid.uuid4().int)[:8]


# ---------------- T01 ----------------
@journey("T01", "Landing page renders hero, live fee calculator and API status")
def t01_landing(page, s):
    page.goto(WEB)
    expect(page.get_by_role("heading", level=1)).to_contain_text("customer intelligence")
    expect(page.get_by_test_id("api-status")).to_contain_text("All systems operational")
    expect(page.get_by_test_id("money-breakdown")).to_contain_text("You pay")
    s.snap("Landing page hero with live pricing calculator (desktop 1440×900)")
    page.locator("#amount").fill("200000")
    expect(page.get_by_test_id("money-breakdown")).to_contain_text("2,23,600")
    s.snap("Fee calculator updated: ₹2,00,000 budget → ₹2,23,600 payable (10% fee + 18% GST)")
    page.locator("#divisions").scroll_into_view_if_needed()
    s.snap("Two-division value proposition")
    page.locator("#trust").scroll_into_view_if_needed()
    s.snap("Trust layer section")


@journey("T01", "Landing page is responsive on mobile")
def t01_mobile(page, s):
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(WEB)
    expect(page.get_by_role("heading", level=1)).to_be_visible()
    s.snap("Landing page on mobile (390×844)")


# ---------------- T02 ----------------
@journey("T02", "New user signs in with OTP, picks roles and lands on dashboard")
def t02_signup(page, s):
    page.goto(f"{WEB}/login")
    s.snap("Sign-in step 1: mobile number")
    page.get_by_label("Mobile number").fill(phone())
    page.get_by_role("button", name="Send code").click()
    expect(page.get_by_test_id("dev-code")).to_be_visible()
    code = page.get_by_test_id("dev-code").inner_text().strip()
    page.get_by_label("6-digit code").fill(code)
    page.get_by_label("Your name").fill("Priya Sharma")
    s.snap("Sign-in step 2: one-time code (development mode shows the code)")
    page.get_by_role("button", name="Verify and continue").click()
    expect(page).to_have_url(f"{WEB}/onboarding")
    page.get_by_test_id("role-business").click()
    page.get_by_test_id("role-creator").click()
    s.snap("Onboarding: Business and Creator roles selected")
    page.get_by_role("button", name="Continue").click()
    expect(page).to_have_url(f"{WEB}/dashboard")
    expect(page.get_by_test_id("setup")).to_contain_text("Register your organisation")  # T15+: live setup progress
    s.snap("Dashboard with role-aware setup checklist")
    page.get_by_test_id("role-switcher").click()
    expect(page.get_by_role("button", name="Creator")).to_be_visible()
    s.snap("Role switcher showing both profiles and their verification status")


@journey("T02", "Wrong OTP shows a clear error")
def t02_wrong_code(page, s):
    page.goto(f"{WEB}/login")
    page.get_by_label("Mobile number").fill(phone())
    page.get_by_role("button", name="Send code").click()
    page.get_by_label("6-digit code").fill("000000")
    page.get_by_role("button", name="Verify and continue").click()
    expect(page.get_by_role("status")).to_contain_text("not correct")
    s.snap("Wrong code: friendly error toast")


@journey("T02", "Participant role requires adult confirmation")
def t02_adult(page, s):
    ui_login(page, phone(), "Ravi Kumar")
    expect(page).to_have_url(f"{WEB}/onboarding")
    page.get_by_test_id("role-participant").click()
    expect(page.get_by_role("button", name="Continue")).to_be_disabled()
    s.snap("Participant role: Continue disabled until 18+ is confirmed")
    page.get_by_test_id("adult-confirm").check()
    page.get_by_role("button", name="Continue").click()
    expect(page).to_have_url(f"{WEB}/dashboard")


# ---------------- T03 ----------------
def onboard(page, roles, name="Test User", adult=False):
    ui_login(page, phone(), name)
    expect(page).to_have_url(f"{WEB}/onboarding")
    for r in roles:
        page.get_by_test_id(f"role-{r}").click()
    if adult:
        page.get_by_test_id("adult-confirm").check()
    page.get_by_role("button", name="Continue").click()
    expect(page).to_have_url(f"{WEB}/dashboard")


@journey("T03", "Creator builds profile with suggested tags and adds social accounts")
def t03_creator(page, s):
    onboard(page, ["creator"], "Arjun Teja")
    page.goto(f"{WEB}/profile")
    page.get_by_label("About you and your content").fill("I review budget smartphones and gadgets, and teach coding in Telugu for college students.")
    kw = page.get_by_label("Your niche keywords")
    for k in ["budget smartphone reviews", "telugu coding tutorials", "college students"]:
        kw.fill(k)
        kw.press("Enter")
    expect(page.get_by_test_id("tag-picker")).to_contain_text("telugu coding tutorials")
    s.snap("Creator writes their own niche keywords, guided by examples (T20 replaced fixed categories)")
    page.get_by_role("button", name="reel").click()
    page.get_by_role("button", name="long video").click()
    page.get_by_label("City").fill("Hyderabad")
    page.get_by_label("State").fill("Telangana")
    page.get_by_label("Languages").fill("telugu, english")
    page.get_by_label("Rate from (₹)").fill("10000")
    page.get_by_label("Rate up to (₹)").fill("30000")
    page.get_by_label("Engagement rate (%)").fill("4.2")
    page.get_by_role("button", name="Save profile").click()
    expect(page.get_by_role("status").first).to_contain_text("Profile saved")
    h = "kiran" + uuid.uuid4().hex[:6]
    page.get_by_label("Handle").fill(h)
    page.get_by_label("Followers").fill("125000")
    page.get_by_label("Profile URL").fill(f"https://instagram.com/{h}")
    page.get_by_role("button", name="Add account").click()
    expect(page.get_by_test_id("socials")).to_contain_text("Self-declared")
    page.get_by_label("Platform").select_option("youtube")
    page.get_by_label("Handle").fill(h)
    page.get_by_label("Followers").fill("48000")
    page.get_by_label("Profile URL").fill(f"https://youtube.com/@{h}")
    page.get_by_role("button", name="Add account").click()
    expect(page.get_by_test_id("socials")).to_contain_text("YouTube")
    s.snap("Saved creator profile: per-platform followers, bands and provenance labels")


@journey("T03", "Lead and participant complete their profiles")
def t03_lead_participant(page, s):
    onboard(page, ["lead", "participant"], "Sunita Reddy", adult=True)
    page.goto(f"{WEB}/profile")
    page.get_by_label("Lead type").select_option("group")
    page.get_by_label("Cities you can cover").fill("hyderabad, warangal")
    page.get_by_label("Participants you can recruit per campaign").fill("150")
    page.get_by_label("Relevant experience").fill("Run a 400-member college volunteer network across Telangana.")
    page.get_by_role("button", name="Save lead profile").click()
    expect(page.get_by_role("status").first).to_contain_text("Lead profile saved")
    s.snap("Lead profile: group lead with coverage and capacity")
    page.get_by_test_id("role-switcher").click()
    page.get_by_role("button", name="Participant").click()
    page.goto(f"{WEB}/profile")
    page.get_by_label("City").fill("Hyderabad")
    page.get_by_label("Languages").fill("telugu, hindi")
    page.get_by_label("Devices").fill("android")
    page.get_by_role("button", name="Save details").click()
    expect(page.get_by_role("status").first).to_contain_text("Details saved")
    s.snap("Participant details with privacy note")


# ---------------- T04 ----------------
ADMIN_PHONE = "+910000000001"


def admin_login(page):
    page.goto(f"{WEB}/login")
    page.get_by_label("Mobile number").fill(ADMIN_PHONE)
    page.get_by_role("button", name="Send code").click()
    code = page.get_by_test_id("dev-code").inner_text().strip()
    page.get_by_label("6-digit code").fill(code)
    page.get_by_role("button", name="Verify and continue").click()
    expect(page).to_have_url(f"{WEB}/dashboard")


@journey("T04", "Business submits organisation; admin requests info, then approves")
def t04_kyb(page, s):
    org = f"Endoxous Labs {uuid.uuid4().hex[:4].upper()} Pvt Ltd"
    onboard(page, ["business"], "Vijay Kumar")
    page.goto(f"{WEB}/organisation")
    page.get_by_label("Legal name").fill(org)
    page.get_by_label("CIN").fill("U72900TG2020PTC123456")
    page.get_by_label("PAN", exact=True).fill("ABCDE12")
    page.get_by_role("button", name="Submit for verification").click()
    expect(page.get_by_role("status").first).to_contain_text("PAN format is invalid")
    s.snap("Validation: invalid PAN rejected with a clear message")
    page.get_by_label("PAN", exact=True).fill("ABCDE1234F")
    page.get_by_label("GSTIN (optional)").fill("36ABCDE1234F1Z5")
    page.get_by_role("button", name="Submit for verification").click()
    expect(page.get_by_test_id("verification-status")).to_contain_text("In review")
    s.snap("Organisation submitted: verification in review")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    ap = ctx2.new_page()
    ap.set_default_timeout(15000)
    admin_login(ap)
    ap.goto(f"{WEB}/admin")
    card = ap.get_by_test_id("queue").locator("div.p-5", has_text=org).first
    expect(card).to_be_visible()
    expect(ap.get_by_test_id("audit-card")).to_contain_text("Intact")
    s.page = ap
    s.snap("Admin verification queue with intact audit chain")
    card.get_by_role("button", name="More info / reject").click()
    ap.get_by_label("Reason shown to the applicant").fill("Please upload the board resolution authorising campaigns.")
    s.snap("Admin requests more information with a reason")
    ap.get_by_role("button", name="Request more information").click()
    expect(ap.get_by_role("status").first).to_contain_text("Decision recorded")
    s.page = page
    page.reload()
    expect(page.get_by_test_id("verification-status")).to_contain_text("board resolution")
    s.snap("Business sees the reviewer's reason and can resubmit")
    page.get_by_role("button", name="Update and resubmit").click()
    expect(page.get_by_test_id("verification-status")).to_contain_text("In review")
    a = admin_sess()
    row = next(x for x in api_call(a, "GET", "/admin/brands", profile=a["pid"])["items"] if x["name"] == org)
    api_checklist(row["profile_id"])  # T23: reviewer ticks the document checklist first
    ap.reload()
    ap.get_by_test_id("queue").locator("div.p-5", has_text=org).first.get_by_role("button", name="Approve").click()
    expect(ap.get_by_role("status").first).to_contain_text("Approved")
    page.reload()
    expect(page.get_by_test_id("verification-status")).to_contain_text("Verified")
    s.snap("Organisation verified")
    ctx2.close()


# ---------------- helpers for T05+ (API-side setup, then sign the browser in) ----------------
import httpx

_ADMIN_TOKEN = {}


def api_login(phone_no, name):
    r = httpx.post(API + "/auth/otp/request", json={"phone": phone_no}).json()
    return httpx.post(API + "/auth/otp/verify", json={"phone": phone_no, "code": r["dev_code"], "display_name": name}).json()


def api_call(sess, method, path, body=None, profile=None):
    h = {"authorization": f"Bearer {sess['access_token']}"}
    if profile:
        h["x-role-profile"] = profile
    r = httpx.request(method, API + path, json=body, headers=h, timeout=20)
    assert r.status_code < 300, f"{method} {path} -> {r.status_code} {r.text}"
    return r.json()


def admin_sess():
    if not _ADMIN_TOKEN:
        d = api_login("+910000000001", "Platform Admin")
        _ADMIN_TOKEN.update(d)
        _ADMIN_TOKEN["pid"] = next(p["id"] for p in d["profiles"] if p["role"] == "admin")
    return _ADMIN_TOKEN


def api_checklist(pid):
    a = admin_sess()
    row = next((x for x in api_call(a, "GET", "/admin/brands", profile=a["pid"])["items"] if x["profile_id"] == pid), None)
    if row:
        for it in api_call(a, "GET", f"/admin/brands/{row['org_id']}", profile=a["pid"])["checklist"]:
            api_call(a, "PUT", f"/admin/brands/{row['org_id']}/items/{it['item']}", {"status": "verified"}, a["pid"])
    return row


def api_approve(pid):
    api_checklist(pid)
    a = admin_sess()
    items = api_call(a, "GET", "/admin/verifications?status=pending", profile=a["pid"])["items"]
    case = next(c for c in items if c["profile_id"] == pid)
    api_call(a, "POST", f"/admin/verifications/{case['id']}/decide", {"decision": "approve"}, a["pid"])


def api_user(name, roles):
    d = api_login(phone(), name)
    pids = {}
    for r in roles:
        pids[r] = api_call(d, "POST", "/me/profiles", {"role": r})["id"]
    d["pids"] = pids
    return d


def api_business(name, org="Acme Learning Pvt Ltd"):
    d = api_user(name, ["business"])
    api_call(d, "POST", "/organisations", {"legal_name": org, "entity_type": "company", "cin": "U72900TG2020PTC123456", "pan": "ABCDE1234F"}, d["pids"]["business"])
    api_approve(d["pids"]["business"])
    return d


def api_creator(name, bio, tags, city, socials, er=4.0, rate=(1_000_000, 2_500_000), formats=("reel",)):
    d = api_user(name, ["creator"])
    pid = d["pids"]["creator"]
    api_call(d, "PUT", "/creators/me", {"bio": bio, "tags": tags, "city": city, "state": "Telangana", "languages": ["telugu", "english"], "formats": list(formats), "rate_min": rate[0], "rate_max": rate[1], "engagement_rate": er}, pid)
    for plat, f in socials:
        h = name.lower().split()[0] + uuid.uuid4().hex[:5]
        api_call(d, "POST", "/creators/me/socials", {"platform": plat, "handle": h, "url": f"https://{plat}.com/{h}", "followers": f}, pid)
    api_call(d, "POST", "/verification/request", {}, pid)
    api_approve(pid)
    return d


def browser_as(page, d, role):
    me = api_call(d, "GET", "/me")
    sess = {"access_token": d["access_token"], "refresh_token": d["refresh_token"], "account": me["account"], "profiles": me["profiles"],
            "active_profile": d["pids"][role]}
    page.goto(WEB)
    page.evaluate("s => localStorage.setItem('ubgm.session', JSON.stringify(s))", sess)


SEEDED = {}


def seed_creators():
    """Six realistic creators so discovery and matching have something to rank."""
    if SEEDED:
        return SEEDED
    tag = uuid.uuid4().hex[:4]
    SEEDED["tag"] = tag
    SEEDED["list"] = [
        api_creator(f"Kiran Varma", f"Budget smartphone and gadget reviews in Telugu, plus coding tips for students.", ["technology", "coding"], "hyderabad", [("instagram", 128_000), ("youtube", 64_000)], er=5.4, rate=(1_500_000, 3_000_000), formats=("reel", "long_video")),
        api_creator(f"Ananya Rao", f"Explains AI tools and productivity apps for working professionals.", ["technology", "business"], "bengaluru", [("linkedin", 42_000), ("instagram", 31_000)], er=6.1, rate=(800_000, 2_000_000), formats=("post", "reel")),
        api_creator(f"Sameer Khan", f"Coding tutorials and dev career advice.", ["coding", "education"], "hyderabad", [("youtube", 210_000)], er=3.9, rate=(2_500_000, 6_000_000), formats=("long_video", "short")),
        api_creator(f"Meera Iyer", f"South Indian home cooking and quick recipes.", ["food"], "chennai", [("instagram", 540_000)], er=2.8, rate=(5_000_000, 9_000_000), formats=("reel",)),
        api_creator(f"Rahul Desai", f"Fitness routines and nutrition for beginners.", ["health"], "pune", [("instagram", 18_000)], er=7.2, rate=(300_000, 900_000), formats=("reel", "story")),
        api_creator(f"Divya Reddy", f"Gadget unboxings and tech news in Telugu.", ["technology"], "hyderabad", [("instagram", 9_400)], er=8.3, rate=(200_000, 600_000), formats=("reel", "story")),
    ]
    return SEEDED


# ---------------- T05 ----------------
@journey("T05", "Verified business publishes a brief and discovers creators with filters")
def t05_brief(page, s):
    seed_creators()
    b = api_business("Vijay Kumar", "Endoxous Learning Pvt Ltd")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/creators")
    expect(page.get_by_test_id("creator-card").first).to_be_visible()
    s.snap("Creator discovery: cards show audience, engagement, rates and data provenance")
    page.get_by_label("Search").fill("telugu")
    page.get_by_label("City").fill("hyderabad")
    expect(page.get_by_test_id("result-count")).to_contain_text("creator")
    page.wait_for_timeout(600)
    s.snap("Filtered: creators mentioning Telugu in Hyderabad")
    page.get_by_test_id("creator-card").filter(has_text="Kiran Varma").first.get_by_role("link", name="Kiran Varma").click()
    expect(page.get_by_role("heading", level=1)).to_contain_text("Kiran Varma")
    s.snap("Public creator profile with per-platform provenance")
    page.goto(f"{WEB}/briefs/new")
    page.get_by_label("Title").fill("Launch reels for our Telugu coding app")
    page.get_by_label("Objective and product").fill("Drive installs among engineering students in Telangana who want to learn coding in Telugu.")
    for k in ["coding", "telugu", "engineering students"]:
        page.get_by_label("Keywords").fill(k)
        page.get_by_label("Keywords").press("Enter")
    page.get_by_label("Target cities").fill("hyderabad")
    page.get_by_test_id("format-picker").get_by_role("button", name="reel").click()
    page.get_by_label("Budget from (₹)").fill("10000")
    page.get_by_label("Budget up to (₹)").fill("30000")
    s.snap("Brief builder")
    page.get_by_role("button", name="Publish brief").click()
    expect(page.get_by_test_id("brief-summary")).to_contain_text("hyderabad")
    s.snap("Published brief")


# ---------------- T06 ----------------
def api_brief(b, **over):
    body = {"title": "Launch reels for our Telugu coding app", "objective": "Drive installs among engineering students in Telangana who want to learn coding in Telugu.",
            "category": "technology", "platforms": ["instagram"], "cities": ["hyderabad"], "formats": ["reel"], "budget_min": 1_000_000, "budget_max": 3_000_000}
    body.update(over)
    return api_call(b, "POST", "/briefs", body, b["pids"]["business"])


@journey("T06", "Brief shows ranked creator matches with explanations")
def t06_matches(page, s):
    seed_creators()
    b = api_business("Vijay Kumar", "Endoxous Learning Pvt Ltd")
    brief = api_brief(b)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/briefs/{brief['id']}")
    rows = page.get_by_test_id("match-row")
    expect(rows.first).to_contain_text("Kiran Varma")
    expect(rows.first.get_by_test_id("reasons")).to_contain_text("Creates technology content")
    page.wait_for_timeout(900)
    s.snap("Ranked matches: score ring, top 3 reasons and data-confidence label")
    rows.first.get_by_role("button", name="Why this match").click()
    expect(rows.first.get_by_test_id("factors")).to_be_visible()
    page.wait_for_timeout(800)
    s.snap("'Why this match' expanded: six weighted factors")


# ---------------- T07 ----------------
@journey("T07", "Business invites a creator; creator accepts and a deal opens")
def t07_invite(page, s):
    seed_creators()
    b = api_business("Vijay Kumar", "Endoxous Learning Pvt Ltd")
    brief = api_brief(b)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/briefs/{brief['id']}")
    row = page.get_by_test_id("match-row").filter(has_text="Kiran Varma").first
    row.get_by_role("button", name="Invite").click()
    row.get_by_label("Message to Kiran Varma").fill("Hi Kiran — we loved your Telugu tech reels. Would you create 2 reels for our app launch?")
    s.snap("Invite with a short message (chat opens only after acceptance)")
    row.get_by_role("button", name="Send invitation").click()
    expect(row).to_contain_text("Sent")
    expect(page.get_by_test_id("invite-count")).to_contain_text("1 invited")
    s.snap("Invitation sent: status shown on the match")
    kiran = SEEDED["list"][0]
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    cp = ctx2.new_page()
    cp.set_default_timeout(15000)
    browser_as(cp, kiran, "creator")
    cp.goto(f"{WEB}/invitations")
    card = cp.get_by_test_id("invitations").locator("div.p-6", has_text="Launch reels").first
    expect(card).to_contain_text("Endoxous Learning Pvt Ltd")
    s.page = cp
    s.snap("Creator inbox: invitation with brand, budget and message")
    card.get_by_role("button", name="Accept").click()
    expect(cp.get_by_test_id("stepper")).to_be_visible()  # T08+: acceptance lands in the live Deal Room
    expect(cp.get_by_role("heading", level=1)).to_contain_text("Launch reels")
    s.snap("Accepted: deal created")
    s.page = page
    ctx2.close()


# ---------------- T08 ----------------
import datetime


def api_deal(b_name="Vijay Kumar", org="Endoxous Learning Pvt Ltd"):
    seed_creators()
    b = api_business(b_name, org)
    brief = api_brief(b)
    kiran = SEEDED["list"][0]
    inv = api_call(b, "POST", f"/briefs/{brief['id']}/invitations", {"creator_profile": kiran["pids"]["creator"], "message": "Hi Kiran!"}, b["pids"]["business"])
    deal = api_call(kiran, "POST", f"/invitations/{inv['id']}/respond", {"accept": True}, kiran["pids"]["creator"])["deal_id"]
    return b, kiran, deal


@journey("T08", "Live chat and offer negotiation lock agreed terms")
def t08_deal_room(page, s):
    b, kiran, deal = api_deal()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("live")).to_contain_text("Live")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    cp = ctx2.new_page()
    cp.set_default_timeout(15000)
    browser_as(cp, kiran, "creator")
    cp.goto(f"{WEB}/deals/{deal}")
    expect(cp.get_by_test_id("live")).to_contain_text("Live")
    page.get_by_label("Message").fill("Hi Kiran! Could you do 2 reels in Telugu for our launch week?")
    page.get_by_role("button", name="Send").click()
    expect(cp.get_by_test_id("messages")).to_contain_text("2 reels in Telugu")  # arrives live, no refresh
    cp.get_by_label("Message").fill("Absolutely — I can add 3 stories too. Sending an offer now.")
    cp.get_by_role("button", name="Send").click()
    expect(page.get_by_test_id("messages")).to_contain_text("3 stories too")
    s.snap("Deal Room: live chat delivered instantly to both parties")
    cp.get_by_role("button", name="Make an offer").click()
    cp.get_by_label("Amount (₹)").fill("25000")
    cp.get_by_label("Due date").fill((datetime.date.today() + datetime.timedelta(days=14)).isoformat())
    cp.get_by_label("Scope").fill("2 Instagram reels (30–45s) + 3 stories, Telugu voiceover")
    cp.get_by_role("button", name="Send offer").click()
    expect(page.get_by_test_id("offers")).to_contain_text("₹25,000")
    page.get_by_test_id("offers").get_by_role("button", name="Counter").click()
    page.get_by_label("Amount (₹)").fill("22000")
    s.snap("Business counters the creator's ₹25,000 offer")
    page.get_by_role("button", name="Send counteroffer").click()
    expect(cp.get_by_test_id("offers")).to_contain_text("₹22,000")
    cp.get_by_test_id("offers").get_by_role("button", name="Accept").click()
    cp.get_by_label("Usage rights").fill("Organic use on brand handles for 6 months")
    s.page = cp
    s.snap("Creator accepts the counteroffer and confirms deliverables, rights and review window")
    cp.get_by_role("button", name="Accept and lock terms").click()
    expect(cp.get_by_test_id("terms")).to_contain_text("Version 1")
    expect(page.get_by_test_id("terms")).to_contain_text("Organic use")  # pushed live to the business
    s.page = page
    s.snap("Terms locked for both parties; milestone created; stepper advanced")
    ctx2.close()


# ---------------- T09 ----------------
def api_agreed(amount=2_200_000):
    b, kiran, deal = api_deal()
    o = api_call(kiran, "POST", f"/deals/{deal}/offers", {"amount": amount, "scope": "2 Instagram reels (30–45s) + 3 stories, Telugu voiceover", "due_on": (datetime.date.today() + datetime.timedelta(days=14)).isoformat()}, kiran["pids"]["creator"])["offers"][0]
    api_call(b, "POST", f"/offers/{o['id']}/accept", {"deliverables": "2 reels + 3 stories with #ad disclosure; Telugu voiceover", "usage_rights": "Organic use for 6 months", "review_days": 5}, b["pids"]["business"])
    return b, kiran, deal


@journey("T09", "Fund, deliver, approve: partner-held funds released with ledger trail")
def t09_money(page, s):
    b, kiran, deal = api_agreed()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    page.get_by_test_id("milestone").get_by_role("button", name="Fund milestone").click()
    expect(page.get_by_test_id("money-breakdown")).to_contain_text("24,596")
    s.snap("Funding: three money lines shown before paying (₹22,000 + ₹2,200 fee + ₹396 GST)")
    page.get_by_role("button", name="Pay ₹24,596").click()
    expect(page.get_by_test_id("milestone")).to_contain_text("Funded")
    expect(page.get_by_test_id("money-lines")).to_contain_text("Held by partner")
    s.snap("Funded: money held by the payment partner")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    cp = ctx2.new_page()
    cp.set_default_timeout(15000)
    browser_as(cp, kiran, "creator")
    cp.goto(f"{WEB}/deals/{deal}")
    cp.get_by_role("button", name="Submit evidence").click()
    cp.get_by_label("What was delivered").fill("Both reels published with #ad disclosure on 18 Dec; 3 stories posted the same evening.")
    cp.get_by_label("Link (optional)").fill("https://instagram.com/p/C9xYz12")
    s.page = cp
    s.snap("Creator submits evidence against the agreed checklist")
    cp.get_by_role("button", name="Submit evidence").last.click()
    expect(cp.get_by_test_id("milestone")).to_contain_text("Submitted")
    s.page = page
    expect(page.get_by_test_id("milestone")).to_contain_text("Review by")  # live update
    s.snap("Business sees evidence live, with review deadline and auto-approval notice")
    page.get_by_role("button", name="Approve & release").click()
    expect(page.get_by_test_id("milestone")).to_contain_text("Released")
    expect(page.get_by_test_id("money-lines")).to_contain_text("22,000")
    expect(page.get_by_test_id("stepper")).to_be_visible()
    s.snap("Approved: ₹22,000 paid to the creator, deal completed")
    a = admin_sess()
    page.evaluate("s => localStorage.setItem('ubgm.session', JSON.stringify(s))",
                  {"access_token": a["access_token"], "refresh_token": a["refresh_token"], "account": a["account"], "profiles": a["profiles"], "active_profile": a["pid"]})
    page.goto(f"{WEB}/admin/ledger")
    expect(page.get_by_text("Trial balance OK")).to_be_visible()
    s.snap("Admin ledger: double-entry totals with a balanced trial balance")
    ctx2.close()


# ---------------- T10 ----------------
def as_admin(page):
    a = admin_sess()
    page.goto(WEB)
    page.evaluate("s => localStorage.setItem('ubgm.session', JSON.stringify(s))",
                  {"access_token": a["access_token"], "refresh_token": a["refresh_token"], "account": a["account"], "profiles": a["profiles"], "active_profile": a["pid"]})


@journey("T10", "Business disputes a submission; admin decides a 60% partial release")
def t10_dispute(page, s):
    b, kiran, deal = api_agreed()
    mid = api_call(b, "GET", f"/deals/{deal}", profile=b["pids"]["business"])["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, b["pids"]["business"])
    api_call(kiran, "POST", f"/milestones/{mid}/evidence", {"description": "Reel 1 (38s) and reel 2 (12s) published with #ad; 3 stories posted.", "url": "https://instagram.com/p/C9xYz12"}, kiran["pids"]["creator"])
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    page.get_by_role("button", name="Raise dispute").click()
    page.get_by_label("Which agreed rule was not met?").select_option("quality_below_spec")
    page.get_by_label("What is wrong, with specific evidence").fill("Reel 2 is only 12 seconds; the agreed checklist says 30–45 seconds per reel.")
    s.snap("Dispute must cite an agreed rule and specific evidence")
    page.get_by_role("button", name="Raise dispute").last.click()
    expect(page.get_by_test_id("dispute-info")).to_contain_text("Under review")
    expect(page.get_by_text("A milestone is under dispute")).to_be_visible()
    s.snap("Disputed: funds for this milestone stay held")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    ap = ctx2.new_page()
    ap.set_default_timeout(15000)
    as_admin(ap)
    ap.goto(f"{WEB}/admin/disputes")
    card = ap.get_by_test_id("disputes").locator("div.p-6").first
    expect(card).to_contain_text("12 seconds")
    card.locator("input[type=range]").fill("60")
    card.get_by_label("Decision note (shared with both parties)").fill("Reel 1 met the checklist; reel 2 did not. 60% released.")
    s.page = ap
    s.snap("Admin weighs agreed terms, evidence and reason; sets a 60% partial release")
    card.get_by_role("button", name="Record decision").click()
    expect(ap.get_by_role("status").first).to_contain_text("Decision recorded")
    s.page = page
    page.reload()
    expect(page.get_by_test_id("dispute-info")).to_contain_text("Partial release")
    expect(page.get_by_test_id("money-lines")).to_contain_text("13,200")
    s.snap("Outcome: ₹13,200 to the creator, remainder refunded; deal completed")
    ctx2.close()


# ---------------- T11 ----------------
@journey("T11", "Both parties rate after completion; reputation appears on the profile")
def t11_rating(page, s):
    b, kiran, deal = api_agreed()
    mid = api_call(b, "GET", f"/deals/{deal}", profile=b["pids"]["business"])["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, b["pids"]["business"])
    api_call(kiran, "POST", f"/milestones/{mid}/evidence", {"description": "Both reels and 3 stories published with #ad disclosure.", "url": "https://instagram.com/p/D1aBc"}, kiran["pids"]["creator"])
    api_call(b, "POST", f"/milestones/{mid}/approve", {}, b["pids"]["business"])
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    r = page.get_by_test_id("rating")
    r.get_by_role("button", name="5 stars").click()
    r.get_by_label("Comment").fill("Delivered two days early; reel 1 drove 1,200 installs. Would work with Kiran again.")
    s.snap("Completed deal: rating form (only available after verified completion)")
    r.get_by_role("button", name="Submit rating").click()
    expect(r).to_contain_text("You rated this engagement")
    page.goto(f"{WEB}/creators/{kiran['pids']['creator']}")
    expect(page.get_by_test_id("reputation")).to_contain_text("Would work with Kiran again")
    s.snap("Creator profile track record: rating, completed deals and completion rate")


# ---------------- T12 ----------------
def api_lead(name="Sunita Reddy", lead_type="group", coverage=("hyderabad", "warangal"), capacity=150):
    d = api_user(name, ["lead"])
    api_call(d, "PUT", "/leads/me", {"lead_type": lead_type, "coverage": list(coverage), "capacity": capacity, "experience": "Runs a 400-member student volunteer network across Telangana."}, d["pids"]["lead"])
    return d


@journey("T12", "Business publishes a campaign; leads apply; best-fit lead selected")
def t12_campaign(page, s):
    b = api_business("Vijay Kumar", "Endoxous Learning Pvt Ltd")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/campaigns/new")
    page.get_by_label("Title").fill("Usability test of our Telugu learning app")
    page.get_by_label("Objective").fill("Find where first-time learners in Telangana get stuck during sign-up and lesson 1.")
    page.get_by_label("Cities").fill("hyderabad, warangal")
    s.snap("Campaign wizard step 1 with live budget breakdown")
    page.get_by_role("button", name="Continue").click()
    page.get_by_label("Participant task").fill("Install the app, complete lesson 1, then answer a 6-question survey about the experience.")
    page.get_by_label("Evidence of completion").fill("Lesson-complete screenshot and submitted survey.")
    page.get_by_label("What counts as a completed participant").fill("Installed, completed lesson 1 and submitted the survey — an install alone does not count.")
    page.get_by_role("button", name="Continue").click()
    page.get_by_label("Participants needed").fill("50")
    page.get_by_label("Incentive each (₹)").fill("200")
    page.get_by_label("Lead fee (₹)").fill("15000")
    page.get_by_label("Lead type").select_option("group")
    expect(page.get_by_test_id("money-breakdown")).to_contain_text("27,950")
    s.snap("Step 3: ₹15,000 lead fee + 50 × ₹200 incentives + 10% fee (₹2,500) + 18% GST on the fee (₹450) = ₹27,950")
    page.get_by_role("button", name="Publish campaign").click()
    expect(page.get_by_role("heading", level=1)).to_contain_text("Usability test")
    cid = page.url.rsplit("/", 1)[-1]
    s.snap("Published campaign: task, evidence, completion rule and budget")
    for name, cov, cap in [("Sunita Reddy", ("hyderabad", "warangal"), 150), ("Campus Connect Collective", ("hyderabad",), 40)]:
        l = api_lead(name, "group", cov, cap)
        api_call(l, "POST", f"/campaigns/{cid}/applications", {"plan": "Recruit through 3 engineering-college coding clubs; daily check-ins; I verify every screenshot before it is submitted.", "proposed_fee": 1_500_000 if cap > 100 else 1_200_000}, l["pids"]["lead"])
    page.reload()
    page.get_by_role("button", name="leads").click()
    expect(page.get_by_test_id("applications")).to_contain_text("Sunita Reddy")
    s.snap("Lead applications ranked by coverage, capacity and track record")
    page.get_by_test_id("applications").locator("div.p-5").first.get_by_role("button", name="Select lead").click()
    expect(page.get_by_test_id("applications")).to_contain_text("Selected")
    page.get_by_role("button", name="overview").click()
    expect(page.get_by_text("Lead agreement in the Deal Room")).to_be_visible()
    s.snap("Lead selected: agreement opens in the Deal Room")


# ---------------- T13 ----------------
def api_recruiting(target=50, study=None, proof=None):
    b = api_business("Vijay Kumar", "Endoxous Learning Pvt Ltd")
    bp = b["pids"]["business"]
    c = api_call(b, "POST", "/campaigns", {"title": "Usability test of our Telugu learning app", "objective": "Find where first-time learners in Telangana get stuck during sign-up and lesson 1.",
        "kind": "app_testing", "cities": ["hyderabad", "warangal"], "task_spec": "Install the app, complete lesson 1, then answer a short survey about the experience.",
        "evidence_spec": "Lesson-complete screenshot", "completion_rule": "Installed, completed lesson 1 and submitted the survey", "target_participants": target,
        "incentive_per_participant": 20_000, "lead_fee": 1_500_000, "starts_on": datetime.date.today().isoformat(), "ends_on": (datetime.date.today() + datetime.timedelta(days=21)).isoformat(), "study": study, "proof_required": proof}, bp)
    api_call(b, "POST", f"/campaigns/{c['id']}/publish", {}, bp)
    lead = api_lead()
    api_call(lead, "POST", f"/campaigns/{c['id']}/applications", {"plan": "Recruit through 3 engineering-college coding clubs; I verify every screenshot.", "proposed_fee": 1_500_000}, lead["pids"]["lead"])
    app = api_call(b, "GET", f"/campaigns/{c['id']}/applications", profile=bp)["items"][0]
    deal = api_call(b, "POST", f"/applications/{app['id']}/select", {}, bp)["deal_id"]
    offer = api_call(b, "GET", f"/deals/{deal}", profile=bp)["offers"][0]
    api_call(b, "POST", f"/offers/{offer['id']}/accept", {"deliverables": "Recruit and verify participants"}, bp)
    return b, lead, c["id"]


def api_participant(name, city="hyderabad"):
    d = api_user(name, ["participant"])
    api_call(d, "PUT", "/participants/me", {"city": city, "languages": ["telugu"], "devices": ["android"], "is_adult": True}, d["pids"]["participant"])
    return d


@journey("T13", "Owner funds incentives; participant consents and gives honest feedback; lead verifies and pays")
def t13_participants(page, s):
    b, lead, cid = api_recruiting()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/campaigns/{cid}")
    page.get_by_role("button", name="participants").click()
    s.snap("Fund the participant incentive pool: incentive + fee + GST per participant")
    page.get_by_role("button", name="Fund ₹").click()
    expect(page.get_by_text("No participants yet")).to_be_visible()
    ravi = api_participant("Ravi Kumar")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    pp = ctx2.new_page()
    pp.set_default_timeout(15000)
    browser_as(pp, ravi, "participant")
    pp.goto(f"{WEB}/tasks")
    s.page = pp
    expect(pp.get_by_test_id("tasks")).to_contain_text("₹200")
    s.snap("Participant task list: earnings shown up front")
    pp.get_by_role("button", name="Join this task").click()
    expect(pp.get_by_test_id("consent")).to_be_visible()
    s.snap("Informed consent: what is collected, who sees it, paid for completion not praise")
    pp.get_by_role("button", name="I agree — start task").click()
    pp.get_by_role("button", name="Rate 3").click()
    pp.get_by_label("What worked well?").fill("Lessons are short and the Telugu explanations are clear.")
    pp.get_by_label("What should be improved?").fill("OTP took two minutes to arrive and the sign-up form asks for too much.")
    pp.get_by_label("Evidence").fill("Screenshot of 'Lesson 1 complete' screen, 18 Dec 7:42 pm")
    s.snap("Honest, mixed feedback — paid the same as positive feedback")
    pp.get_by_role("button", name="Submit feedback").click()
    expect(pp.get_by_test_id("tasks")).to_contain_text("Waiting for verification")
    for n, (w, i) in enumerate([("Clear Telugu audio", "OTP was slow to arrive"), ("Nice lesson pacing", "Sign-up OTP failed once")]):
        x = api_participant(["Lakshmi Devi", "Imran Shaikh"][n])
        pid = api_call(x, "POST", f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}, x["pids"]["participant"])["id"]
        api_call(x, "POST", f"/participations/{pid}/consent", {}, x["pids"]["participant"])
        api_call(x, "POST", f"/participations/{pid}/submit", {"rating": 4 - n, "what_worked": w, "what_to_improve": i, "evidence": f"Lesson-complete screenshot #{n}"}, x["pids"]["participant"])
    ctx3 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    lp = ctx3.new_page()
    lp.set_default_timeout(15000)
    browser_as(lp, lead, "lead")
    lp.goto(f"{WEB}/campaigns/{cid}")
    lp.get_by_role("button", name="participants").click()
    expect(lp.get_by_test_id("participants")).to_contain_text("Ravi K.")  # T14+: short names only
    s.page = lp
    s.snap("Lead reviews submissions (first name, last initial and answers only — no phone numbers)")
    lp.get_by_test_id("participants").locator("div.p-4", has_text="Ravi K.").get_by_role("button", name="Verify & pay").click()
    expect(lp.get_by_test_id("participants").locator("div.p-4", has_text="Ravi K.")).to_contain_text("Paid")
    s.snap("Verified: ₹200 incentive paid from the funded pool")
    s.page = page
    ctx2.close(); ctx3.close()


# ---------------- T14 ----------------
@journey("T14", "Campaign report: funnel, ratings, themes, critical feedback, method; close and refund")
def t14_report(page, s):
    b, lead, cid = api_recruiting(target=12)
    bp = b["pids"]["business"]
    api_call(b, "POST", f"/campaigns/{cid}/fund-incentives", {}, bp)
    answers = [
        (4, "Lessons are short and the Telugu audio is clear", "OTP took two minutes to arrive"),
        (2, "Content is good", "OTP never arrived; signup failed twice on Jio network"),
        (5, "Loved the short lessons and quizzes", "Add offline download for lessons"),
        (3, "Clear Telugu explanations", "Signup form asks too many details; OTP slow"),
        (4, "Quizzes after lessons help", "Dark mode for night study"),
        (1, "Nothing worked for me", "Could not finish signup — OTP error every time"),
        (4, "Short lessons fit my bus commute", "Offline download would help on weak network"),
    ]
    names = ["Ravi Kumar", "Lakshmi Devi", "Imran Shaikh", "Sravani Rao", "Arun Naidu", "Fatima Begum", "Kiran Goud"]
    for (rating, w, imp), name in zip(answers, names):
        x = api_participant(name)
        pid = api_call(x, "POST", f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}, x["pids"]["participant"])["id"]
        api_call(x, "POST", f"/participations/{pid}/consent", {}, x["pids"]["participant"])
        api_call(x, "POST", f"/participations/{pid}/submit", {"rating": rating, "what_worked": w, "what_to_improve": imp, "evidence": f"Lesson-complete screenshot {name}"}, x["pids"]["participant"])
    for p in api_call(lead, "GET", f"/campaigns/{cid}/participations", profile=lead["pids"]["lead"])["items"]:
        api_call(lead, "POST", f"/participations/{p['id']}/verify", {"approve": True}, lead["pids"]["lead"])
    browser_as(page, b, "business")
    page.goto(f"{WEB}/campaigns/{cid}")
    page.get_by_role("button", name="report").click()
    expect(page.get_by_test_id("report")).to_contain_text("n = 7")
    page.wait_for_timeout(900)
    s.snap("Report: funnel against target, rating distribution and small-sample caution")
    page.get_by_test_id("themes-improve").scroll_into_view_if_needed()
    expect(page.get_by_test_id("themes-improve")).to_contain_text("OTP")  # T15+: acronyms upper-cased
    s.snap("Recurring themes: OTP and sign-up issues dominate 'what to improve'")
    page.get_by_test_id("critical").scroll_into_view_if_needed()
    s.snap("Critical and mixed feedback preserved in full")
    page.get_by_role("button", name="Close campaign and refund unused").click()
    expect(page.get_by_role("status").first).to_contain_text("refunded")
    s.snap("Closed: unused incentives (5 × ₹223.60) refunded to the business")


# ---------------- T15 ----------------
@journey("T15", "Role-aware dashboards with live figures and next actions")
def t15_dashboards(page, s):
    b, kiran, deal = api_agreed()
    mid = api_call(b, "GET", f"/deals/{deal}", profile=b["pids"]["business"])["milestones"][0]["id"]
    browser_as(page, b, "business")
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_test_id("actions")).to_contain_text("milestone to fund")
    expect(page.get_by_test_id("setup")).to_contain_text("3/4")  # org, verified, brief done; campaign pending
    page.wait_for_timeout(700)
    s.snap("Business dashboard: live figures, next actions and real setup progress")
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, b["pids"]["business"])
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_test_id("actions")).to_contain_text("funded milestone to deliver")
    page.wait_for_timeout(700)
    s.snap("Creator dashboard: earnings, deals and what to deliver next")
    as_admin(page)
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_test_id("stats")).to_contain_text("Collected via partner")
    page.wait_for_timeout(700)
    s.snap("Admin dashboard: verification and dispute queues, money collected and fees")


@journey("T15", "Mobile layouts: dashboard, Deal Room, tasks and role switcher (390×844)")
def t15_mobile(page, s):
    page.set_viewport_size({"width": 390, "height": 844})
    b, kiran, deal = api_agreed()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_test_id("stats")).to_be_visible()
    page.wait_for_timeout(600)
    s.snap("Mobile dashboard")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("live")).to_contain_text("Live")
    s.snap("Mobile Deal Room")
    ravi = api_participant("Ravi Kumar")
    browser_as(page, ravi, "participant")
    page.goto(f"{WEB}/tasks")
    page.wait_for_timeout(500)
    s.snap("Mobile tasks page")
    page.get_by_role("button", name="Participant").first.click()
    expect(page.get_by_test_id("mobile-roles")).to_be_visible()
    s.snap("Mobile role switcher")


# ---------------- T16 ----------------
@journey("T16", "Web performance budget and security headers on key pages")
def t16_perf(page, s):
    results = []
    for path in ["/", "/login"]:
        resp = page.goto(WEB + path, wait_until="load")
        h = resp.headers
        assert "frame-ancestors 'none'" in h["content-security-policy"] and h["x-frame-options"] == "DENY"
        lcp = page.evaluate("""() => new Promise(r => { new PerformanceObserver(l => { const e = l.getEntries(); r(e[e.length-1].startTime); }).observe({type: 'largest-contentful-paint', buffered: true}); setTimeout(() => r(-1), 3000); })""")
        cls = page.evaluate("""() => new Promise(r => { let v = 0; new PerformanceObserver(l => { for (const e of l.getEntries()) if (!e.hadRecentInput) v += e.value; }).observe({type: 'layout-shift', buffered: true}); setTimeout(() => r(v), 1200); })""")
        results.append((path, lcp, cls))
        assert 0 < lcp < 2000, f"LCP {lcp} ms on {path}"
        assert cls < 0.05, f"CLS {cls} on {path}"
    page.goto(WEB)
    page.evaluate("r => { const d = document.createElement('div'); d.id='perf'; d.style.cssText='position:fixed;bottom:24px;left:24px;z-index:99;background:#0f172a;color:#fff;padding:14px 18px;border-radius:14px;font:500 14px Inter;box-shadow:0 10px 30px rgba(0,0,0,.25)'; d.innerHTML = r.map(x => `${x[0]} — LCP ${Math.round(x[1])} ms · CLS ${x[2].toFixed(3)}`).join('<br>') + '<br><span style=opacity:.7>Budget: LCP < 2000 ms, CLS < 0.05 · CSP and frame protection on</span>'; document.body.appendChild(d); }", results)
    s.snap("Measured in headless Chrome: Largest Contentful Paint and layout shift within budget")


@journey("T16", "Admin sees duplicate-PAN risk flag before approving")
def t16_risk(page, s):
    for name in ["Lotus Foods", "Lotus Foods Retail"]:
        d = api_user("Owner " + name, ["business"])
        api_call(d, "POST", "/organisations", {"legal_name": f"{name} Pvt Ltd", "entity_type": "company", "cin": "U15400TG2021PTC654321", "pan": "LOTUS4321F"}, d["pids"]["business"])
    as_admin(page)
    page.goto(f"{WEB}/admin")
    expect(page.get_by_test_id("risk-flag").first).to_contain_text("PAN also used by 1 other")
    s.snap("Verification queue: same PAN on two organisations flagged for review")


# ---------------- T17 ----------------
@journey("T17", "Amplivoca brand: title, logo, tagline and division names across key screens")
def t17_brand(page, s):
    page.goto(WEB)
    expect(page).to_have_title("Amplivoca — Amplify your brand. Hear the truth.")
    expect(page.get_by_role("link", name="Amplivoca home").first).to_be_visible()
    expect(page.get_by_text("Amplify your brand. Hear the truth.").first).to_be_visible()
    s.snap("Landing page with the Amplivoca logo, tagline and title")
    page.locator("#divisions").scroll_into_view_if_needed()
    expect(page.get_by_text("Amplivoca Amplify", exact=True)).to_be_visible()
    expect(page.get_by_text("Amplivoca Pulse", exact=True)).to_be_visible()
    s.snap("Division names: Amplivoca Amplify and Amplivoca Pulse")
    page.goto(f"{WEB}/login")
    expect(page.get_by_text("The Amplivoca trust promise")).to_be_visible()
    s.snap("Sign-in screen with the Amplivoca trust promise")
    b, kiran, deal = api_agreed()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_text("Amplify · Creator deal").first).to_be_visible()
    s.snap("Deal Room labelled with its division")
    html = page.request.get(f"{WEB}/icon.svg")
    assert html.ok and "F97362" in html.text()


# ---------------- T19 ----------------
@journey("T19", "Brand wording and type, invite from a creator profile, open-offer amount, mobile invite sheet")
def t19_brand(page, s):
    page.goto(WEB)
    expect(page.get_by_role("button", name="Start as a brand")).to_be_visible()
    seed_creators()
    b = api_business("Neha Kapoor", "Millet Bites Foods")
    brief = api_brief(b, title="Reels for our millet snack launch")
    kiran = SEEDED["list"][0]
    fresh = api_user("Arjun Mehta", ["business"])
    browser_as(page, fresh, "business")
    page.goto(f"{WEB}/organisation")
    page.get_by_label("Legal name").fill("Arjun Design Studio")
    page.get_by_label("What best describes you").select_option("solo_professional")
    page.get_by_label("Legal entity type").select_option("foreign")
    s.snap("Organisation: 'What best describes you' — company, startup, small business, solo professional, NGO, agency")
    page.get_by_role("button", name="Submit for verification").click()
    expect(page.get_by_text("Submitted for verification")).to_be_visible()
    me = api_call(fresh, "GET", "/organisations/mine", profile=fresh["pids"]["business"])
    assert me["organisation"]["brand_kind"] == "solo_professional"
    browser_as(page, b, "business")
    page.goto(f"{WEB}/creators/{kiran['pids']['creator']}")
    page.get_by_test_id("invite-to-brief").click()
    page.get_by_label("Brief").select_option(brief["id"])
    page.get_by_label("Message to Kiran Varma").fill("Hi Kiran, would love 2 reels for our millet snack.")
    s.snap("Creator profile: brand invites straight from the profile")
    page.get_by_role("button", name="Send invitation").click()
    expect(page.get_by_text("Invitation sent to Kiran Varma")).to_be_visible()
    inv = api_call(kiran, "GET", "/invitations/mine", profile=kiran["pids"]["creator"])
    mine = [i for i in inv["items"] if i["brief"]["title"] == "Reels for our millet snack launch"]
    assert mine, "invitation from profile not received"
    deal = api_call(kiran, "POST", f"/invitations/{mine[0]['id']}/respond", {"accept": True}, kiran["pids"]["creator"])["deal_id"]
    api_call(kiran, "POST", f"/deals/{deal}/offers", {"amount": 1_800_000, "scope": "2 Instagram reels in Telugu", "due_on": "2030-01-15"}, kiran["pids"]["creator"])
    page.goto(f"{WEB}/deals")
    expect(page.get_by_text("₹18,000").first).to_be_visible()
    s.snap("Deal Room list shows the open offer amount before terms are locked")
    # phone width: invite sheet stays on screen; banner no longer covers the header
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(f"{WEB}/briefs/{brief['id']}")
    btn = page.get_by_role("button", name="Invite").first
    btn.scroll_into_view_if_needed()
    btn.click()
    box = page.get_by_role("button", name="Send invitation").bounding_box()
    assert box and box["x"] >= 0 and box["x"] + box["width"] <= 390, box
    s.snap("Phone: invite message opens as a bottom sheet fully on screen")
    page.goto(f"{WEB}/login")
    page.get_by_label("Mobile number").fill(phone())
    page.get_by_role("button", name="Send code").click()
    expect(page.get_by_text("Development mode — your code is")).to_be_visible()


# ---------------- T20 ----------------
@journey("T20", "Creators and brands write their own keywords with guidance; matching explains keyword overlap")
def t20_keywords(page, s):
    tag = uuid.uuid4().hex[:4]
    cr = api_user(f"Lakshmi {tag}", ["creator"])
    browser_as(page, cr, "creator")
    page.goto(f"{WEB}/profile")
    expect(page.get_by_test_id("tag-picker-guide")).to_contain_text("Write keywords the way a brand would search for you")
    page.get_by_label("About you and your content").fill("Healthy millet recipes and snack reviews in Telugu for busy students.")
    kw = page.get_by_label("Your niche keywords")
    kw.fill("lifestyle")
    expect(page.get_by_test_id("tag-picker-tip")).to_contain_text("very broad")
    s.snap("Live tip: a broad keyword like 'lifestyle' gets specific suggestions")
    kw.fill("")
    for k in ["healthy millet recipes", "snack reviews", "telugu cooking"]:
        kw.fill(k)
        kw.press("Enter")
    page.get_by_label("City").fill("Hyderabad")
    page.get_by_role("button", name="Save profile").click()
    expect(page.get_by_role("status").first).to_contain_text("Profile saved")
    s.snap("Creator profile with self-written niche keywords and the 'why it matters' guide")
    h = f"lakshmi{tag}"
    api_call(cr, "POST", "/creators/me/socials", {"platform": "instagram", "handle": h, "url": f"https://instagram.com/{h}", "followers": 42_000}, cr["pids"]["creator"])
    api_call(cr, "POST", "/verification/request", {}, cr["pids"]["creator"])
    api_approve(cr["pids"]["creator"])
    b = api_business(f"Ravi {tag}", "Millet Bites Foods")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/briefs/new")
    expect(page.get_by_test_id("brief-keywords-guide")).to_contain_text("Describe your product, audience and niche")
    page.get_by_label("Title").fill("Reels for our millet snack launch")
    page.get_by_label("Objective and product").fill("Two Telugu reels showing students enjoying our millet snacks between classes.")
    for k in ["millet snacks", "telugu"]:
        page.get_by_label("Keywords").fill(k)
        page.get_by_label("Keywords").press("Enter")
    page.get_by_label("Target cities").fill("hyderabad")
    page.get_by_label("Budget from (₹)").fill("10000")
    page.get_by_label("Budget up to (₹)").fill("25000")
    s.snap("Brief builder: brand writes keywords instead of picking a category")
    page.get_by_role("button", name="Publish brief").click()
    expect(page.get_by_test_id("brief-keywords-view")).to_contain_text("millet snacks")
    card = page.get_by_test_id("match-row").filter(has_text=f"Lakshmi {tag}").first
    expect(card).to_contain_text("Matches all your keywords: millet snacks, telugu")
    card.scroll_into_view_if_needed()
    s.snap("Ranked match explains which of the brand's keywords the creator covers")
    page.goto(f"{WEB}/creators")
    page.get_by_label("Search").fill("millet")
    expect(page.get_by_test_id("creator-card").filter(has_text=f"Lakshmi {tag}")).to_be_visible()
    s.snap("Brands search creators by keyword")


# ---------------- T21 ----------------
@journey("T21", "Creator uploads a profile photo; brand uploads its official logo; photos show on cards and profiles")
def t21_media(page, s):
    import io
    from PIL import Image, ImageDraw
    def picture(path, fg, bg, text):
        im = Image.new("RGB", (900, 900), bg)
        d = ImageDraw.Draw(im)
        d.ellipse((250, 150, 650, 550), fill=fg)
        d.rectangle((180, 560, 720, 900), fill=fg)
        d.text((40, 40), text, fill=(255, 255, 255))
        im.save(path, "PNG")
        return path
    tag = uuid.uuid4().hex[:4]
    cr = api_creator(f"Pooja {tag}", "Budget travel vlogs across South India.", ["budget travel", "south india road trips"], "hyderabad", [("instagram", 61_000)])
    browser_as(page, cr, "creator")
    page.goto(f"{WEB}/profile")
    expect(page.get_by_test_id("avatar-upload")).to_contain_text("Profile photo")
    page.get_by_label("Profile photo").set_input_files(picture("/tmp/pooja.png", (250, 180, 140), (91, 75, 255), "photo"))
    expect(page.get_by_text("Profile photo updated")).to_be_visible()
    expect(page.get_by_test_id("avatar-preview")).to_have_attribute("src", re.compile(r"/media/"))
    s.snap("Creator uploads a profile photo (resized in the browser before upload)")
    b = api_business(f"Neha {tag}", "Millet Bites Foods")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/organisation")
    page.get_by_label("Official logo").set_input_files(picture("/tmp/logo.png", (249, 115, 98), (255, 255, 255), "LOGO"))
    expect(page.get_by_text("Logo updated")).to_be_visible()
    expect(page.get_by_test_id("logo-preview")).to_have_attribute("src", re.compile(r"/media/"))
    s.snap("Brand uploads its official logo")
    page.goto(f"{WEB}/creators")
    page.get_by_label("Search").fill(f"Pooja {tag}")
    card = page.get_by_test_id("creator-card").filter(has_text=f"Pooja {tag}").first
    expect(card.get_by_test_id("creator-avatar")).to_have_attribute("src", re.compile(r"/media/"))
    s.snap("Creator card in discovery shows the real photo")
    card.get_by_role("link", name=f"Pooja {tag}").click()
    img = page.get_by_test_id("profile-avatar")
    expect(img).to_have_attribute("src", re.compile(r"/media/"))
    assert page.evaluate("() => document.querySelector('[data-testid=profile-avatar]').naturalWidth") > 0
    s.snap("Creator profile header with photo")


# ---------------- T22 ----------------
@journey("T22", "Creator verifies a Threads account with a bio code; brand verifies its website; admin confirms both")
def t22_ownership(page, s):
    tag = uuid.uuid4().hex[:4]
    cr = api_creator(f"Hari {tag}", "Gadget reviews in Telugu.", ["gadget reviews"], "hyderabad", [])
    browser_as(page, cr, "creator")
    page.goto(f"{WEB}/profile")
    page.get_by_label("Platform").select_option("threads")
    page.get_by_label("Handle").fill(f"hari{tag}")
    page.get_by_label("Followers").fill("23000")
    page.get_by_label("Profile URL").fill(f"https://www.threads.net/@hari{tag}")
    page.get_by_role("button", name="Add account").click()
    expect(page.get_by_test_id("socials")).to_contain_text("Threads")
    expect(page.get_by_test_id("socials")).to_contain_text("Not verified")
    page.get_by_role("button", name="Verify ownership").click()
    code = page.get_by_test_id("verify-code").inner_text().strip()
    assert re.fullmatch(r"AMPV-[A-Z2-9]{5}", code), code
    s.snap("Creator gets a short code to put in their bio or a pinned post")
    page.get_by_role("button", name="I've added it").click()
    expect(page.get_by_test_id("socials")).to_contain_text("Check in review")
    b = api_business(f"Neha {tag}", "Millet Bites Foods")
    api_call(b, "POST", "/organisations/mine/links", {"kind": "website", "url": f"https://milletbites{tag}.example"}, b["pids"]["business"])
    browser_as(page, b, "business")
    page.goto(f"{WEB}/organisation")
    expect(page.get_by_test_id("brand-links")).to_contain_text(f"milletbites{tag}.example")
    page.get_by_test_id("brand-links").get_by_role("button", name="Verify ownership").click()
    expect(page.get_by_test_id("brand-links")).to_contain_text("meta tag")
    s.snap("Brand gets a code to place on its official website")
    page.get_by_role("button", name="I've added it").click()
    expect(page.get_by_test_id("brand-links")).to_contain_text("Check in review")
    a = dict(admin_sess())
    a["pids"] = {"admin": a["pid"]}
    browser_as(page, a, "admin")
    page.goto(f"{WEB}/admin/ownership")
    row = page.get_by_test_id("ownership-row").filter(has_text=f"Hari {tag}")
    expect(row.get_by_test_id("queue-code")).to_have_text(code)
    s.snap("Admin opens each link and looks for the code")
    row.get_by_role("button", name="Code found").click()
    expect(page.get_by_text("Marked verified")).to_be_visible()
    brow = page.get_by_test_id("ownership-row").filter(has_text="Millet Bites Foods")
    brow.get_by_label("Note").fill("Code not on the home page yet")
    brow.get_by_role("button", name="Not found").click()
    expect(page.get_by_text("Marked not found")).to_be_visible()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/creators/{cr['pids']['creator']}")
    expect(page.get_by_text("Handle verified").first).to_be_visible()
    s.snap("Brands see 'Handle verified' on the creator's Threads account")
    page.goto(f"{WEB}/organisation")
    expect(page.get_by_test_id("brand-links")).to_contain_text("Code not found")
    expect(page.get_by_role("button", name="Try again with a new code")).to_be_visible()


# ---------------- T23 ----------------
@journey("T23", "Home page explains verification; admin ticks the document checklist; creators see 'What we verified'; 4-monthly re-check")
def t23_brand_verification(page, s):
    import subprocess
    page.goto(WEB)
    page.locator("#how-we-verify").scroll_into_view_if_needed()
    expect(page.get_by_test_id("how-we-verify")).to_contain_text("re-checked every 4 months")
    page.wait_for_timeout(700)
    s.snap("Home page: how we verify every brand, re-checked every 4 months")
    tag = uuid.uuid4().hex[:4].upper()
    org = f"Millet Bites {tag} Foods Pvt Ltd"
    b = api_user(f"Neha {tag}", ["business"])
    api_call(b, "POST", "/organisations", {"legal_name": org, "entity_type": "company", "brand_kind": "startup", "cin": "U72900TG2020PTC123456", "pan": "ABCDE1234F", "gstin": "36ABCDE1234F1Z5"}, b["pids"]["business"])
    browser_as(page, b, "business")
    page.goto(f"{WEB}/organisation")
    f = page.get_by_test_id("brand-profile-form")
    f.get_by_label("About your products or services").fill("We bake millet snacks for students and office-goers, sold in 40 Hyderabad stores and online.")
    f.get_by_label("Website").fill("https://milletbites.example")
    f.get_by_label("Contact email").fill("milletbites.foods@gmail.com")
    f.get_by_label("City").fill("Hyderabad")
    f.get_by_label("Year founded").fill("2022")
    f.get_by_role("button", name="Save brand profile").click()
    expect(page.get_by_text("Brand profile saved")).to_be_visible()
    s.snap("Brand fills its public profile — a Gmail contact email is fine")
    a = dict(admin_sess())
    a["pids"] = {"admin": a["pid"]}
    browser_as(page, a, "admin")
    page.goto(f"{WEB}/admin/brands")
    page.get_by_test_id("stage-tabs").get_by_role("button", name=re.compile("Submitted")).click()
    row = page.get_by_test_id("brand-row").filter(has_text=org)
    expect(row).to_contain_text("0/10 checked")
    s.snap("Admin board: brands by stage with checklist progress")
    row.click()
    expect(page.get_by_test_id("checklist")).to_contain_text("Incorporation")
    for item in ["incorporation", "pan", "gst"]:
        page.get_by_test_id(f"item-{item}").get_by_role("button", name="Verified").click()
        page.wait_for_timeout(250)
    page.get_by_test_id("item-dpiit").get_by_role("button", name="N/A").click()
    expect(page.get_by_test_id("decision")).to_contain_text("not yet reviewed")
    s.snap("Reviewer works through the document checklist; approval waits until every item is reviewed")
    row_api = next(x for x in api_call(a, "GET", "/admin/brands", profile=a["pid"])["items"] if x["name"] == org)
    for it in api_call(a, "GET", f"/admin/brands/{row_api['org_id']}", profile=a["pid"])["checklist"]:
        if it["status"] == "pending":
            api_call(a, "PUT", f"/admin/brands/{row_api['org_id']}/items/{it['item']}", {"status": "verified" if it["item"] != "udyam" else "not_provided"}, a["pid"])
    page.reload()
    page.get_by_test_id("decision").get_by_role("button", name="Approve").click()
    expect(page.get_by_text("Decision recorded")).to_be_visible()
    expect(page.get_by_test_id("decision")).to_contain_text("next check")
    s.snap("Approved: verified today, next check in 4 months")
    seed_creators()
    kiran = SEEDED["list"][0]
    brief = api_brief(b, title=f"Millet snack reels {tag}")
    api_call(b, "POST", f"/briefs/{brief['id']}/invitations", {"creator_profile": kiran["pids"]["creator"], "message": "Hi Kiran"}, b["pids"]["business"])
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/invitations")
    page.get_by_test_id("invite-from").filter(has_text=re.compile(org, re.I)).first.click()
    box = page.get_by_test_id("what-we-verified")
    expect(box).to_contain_text("GST registration")
    expect(box).to_contain_text("Authorised person")
    expect(box).not_to_contain_text("Bank account")
    expect(box).not_to_contain_text("Udyam")
    expect(page.get_by_test_id("recheck-dates")).to_contain_text("re-checked every 4 months")
    s.snap("Creator checks the brand: 'What we verified' with dates; private items and numbers hidden")
    subprocess.run(["psql", "-h", "localhost", "-U", "postgres", "-d", "ubgm_test", "-qc",
                    f"UPDATE organisation SET next_check_on = current_date - 1 WHERE id = '{row_api['org_id']}'"], check=True)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_text(re.compile("Re-verification overdue"))).to_be_visible()
    s.snap("Overdue re-check: the brand is told new briefs are paused until it's done")


# ---------------- T25 ----------------
@journey("T25", "Brand creates a tracked link and promo code; clicks and recorded sales show cost per order")
def t25_results(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    card = page.get_by_test_id("results")
    card.get_by_label("Where should the link go?").fill("https://milletbites.example/launch")
    s.snap("Brand sets up results tracking for the deal")
    card.get_by_role("button", name="Create tracked link").click()
    expect(page.get_by_text("Tracked link and promo code ready")).to_be_visible()
    link = card.get_by_test_id("tracked-link").inner_text().strip()
    code = card.get_by_test_id("promo-code").inner_text().strip()
    for i in range(4):
        r = human_click(link, i)
        assert r.status_code == 302 and r.headers["location"] == "https://milletbites.example/launch"
    card.get_by_label("Orders with this code").fill("40")
    card.get_by_label("Revenue (₹)").fill("60000")
    card.get_by_role("button", name="Record").click()
    expect(page.get_by_text("Sales recorded")).to_be_visible()
    expect(card.get_by_test_id("results-stats")).to_contain_text("4")
    expect(card.get_by_test_id("unit-costs")).to_contain_text("cost per order ₹500")
    expect(card.get_by_test_id("unit-costs")).to_contain_text("3×")
    card.scroll_into_view_if_needed()
    s.snap("Results: 4 clicks, 40 orders, ₹60,000 revenue — ₹500 per order, revenue 3× the fee")
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("results").get_by_test_id("promo-code")).to_have_text(code)
    expect(page.get_by_test_id("results")).to_contain_text("Put this link in your bio")
    page.get_by_test_id("results").scroll_into_view_if_needed()
    s.snap("Creator sees the same link and promo code to use in their content")


# ---------------- T26 ----------------
@journey("T26", "Brand sees creator deals and customer campaigns in one Results view with cost per result")
def t26_results_overview(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp = b["pids"]["business"]
    t = api_call(b, "POST", f"/deals/{deal}/tracking", {"destination_url": "https://milletbites.example"}, bp)
    for i in range(5):
        human_click(API + t["tracking"]["path"], i)
    api_call(b, "POST", f"/deals/{deal}/sales", {"orders": 40, "revenue": 6_000_000}, bp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/dashboard")
    page.get_by_role("link", name="Results").first.click()
    expect(page).to_have_url(f"{WEB}/results")
    expect(page.get_by_test_id("result-totals")).to_contain_text("₹500")
    expect(page.get_by_test_id("roas")).to_contain_text("3×")
    expect(page.get_by_test_id("best-creators")).to_contain_text("Kiran Varma")
    expect(page.get_by_test_id("amplify-results")).to_contain_text("40")
    s.snap("Results: spend, clicks, orders, revenue, cost per order and the best-performing creators")
    page.get_by_test_id("pulse-results").scroll_into_view_if_needed()
    s.snap("Customer campaigns (Pulse) in the same view: responses, rating and cost per response")


# ---------------- T27 ----------------
@journey("T27", "Creator shares a draft; live ad-label check; brand asks for changes, then approves")
def t27_drafts(page, s):
    b, kiran, deal = api_agreed()
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    card = page.get_by_test_id("drafts")
    card.get_by_label("Caption").fill("Exam-week snack hack: Millet Bites keep me going through late-night revision!")
    expect(card.get_by_test_id("disclosure-live")).to_contain_text("Add a clear ad label")
    card.get_by_label("Draft preview URL (optional)").fill("https://drive.example/reel-v1")
    card.scroll_into_view_if_needed()
    s.snap("Creator writes the caption — live check warns that the ad label is missing")
    card.get_by_role("button", name="Share draft").click()
    expect(page.get_by_text("Draft shared with the brand")).to_be_visible()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    v1 = page.get_by_test_id("draft-v1")
    expect(v1.get_by_role("button", name="Approve to post")).to_be_disabled()
    v1.get_by_label("Note to creator").fill("Please add #ad at the very start, as ASCI requires.")
    v1.scroll_into_view_if_needed()
    s.snap("Brand can't approve without a visible ad label, so it asks for changes")
    v1.get_by_role("button", name="Ask for changes").click()
    expect(page.get_by_text("Changes requested").first).to_be_visible()
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    card = page.get_by_test_id("drafts")
    card.get_by_label("Caption").fill("#ad Exam-week snack hack: Millet Bites keep me going through late-night revision!")
    expect(card.get_by_test_id("disclosure-live")).to_contain_text("good")
    card.get_by_role("button", name="Share draft").click()
    expect(page.get_by_test_id("draft-v2")).to_contain_text("Waiting for brand")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    page.get_by_test_id("draft-v2").get_by_role("button", name="Approve to post").click()
    expect(page.get_by_test_id("draft-v2")).to_contain_text("Approved to post")
    page.get_by_test_id("drafts").scroll_into_view_if_needed()
    s.snap("Draft 2 approved to post; draft 1 keeps the brand's note for the record")


# ---------------- T28 ----------------
@journey("T28", "Contact details hidden until money is held; brand hires the creator again at a lower fee")
def t28_on_platform(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp, kp = b["pids"]["business"], kiran["pids"]["creator"]
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("contact-note")).to_contain_text("appear once the first payment is held")
    page.get_by_placeholder("Write a message…").fill("Let's talk on WhatsApp, 98765 43210")
    page.get_by_role("button", name="Send").click()
    expect(page.get_by_text("Contact details are hidden until the first payment is held")).to_be_visible()
    expect(page.get_by_test_id("messages")).to_contain_text("[contact hidden until the first payment is held]")
    expect(page.get_by_test_id("messages")).not_to_contain_text("98765 43210")
    s.snap("Before any payment is held, phone numbers and emails in chat are hidden")
    mid = api_call(b, "GET", f"/deals/{deal}", profile=bp)["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, bp)
    api_call(kiran, "POST", f"/milestones/{mid}/evidence", {"description": "Both reels published with #ad and 3 stories", "url": "https://instagram.com/p/xyz789"}, kp)
    api_call(b, "POST", f"/milestones/{mid}/approve", {}, bp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("rehire")).to_be_visible()
    s.snap("Completed deal: 'Hire again' at 8% instead of 10% for repeat work")
    page.get_by_test_id("rehire").click()
    expect(page.get_by_text("New deal started at the repeat-work fee")).to_be_visible()
    expect(page.get_by_text("Repeat hire · 8% fee")).to_be_visible()
    expect(page.get_by_role("heading", level=1)).to_contain_text("(repeat)")
    s.snap("New repeat deal opens straight away, marked with the lower fee")


@journey("T31", "Two-way trust score with reasons on creators and brands; bot and repeat clicks are not counted")
def t31_trust(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp, kp = b["pids"]["business"], kiran["pids"]["creator"]
    mid = api_call(b, "GET", f"/deals/{deal}", profile=bp)["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, bp)
    api_call(kiran, "POST", f"/milestones/{mid}/evidence", {"description": "Both reels published with #ad and 3 stories", "url": "https://instagram.com/p/trust31"}, kp)
    api_call(b, "POST", f"/milestones/{mid}/approve", {}, bp)
    api_call(b, "POST", f"/deals/{deal}/ratings", {"score": 5}, bp)
    api_call(kiran, "POST", f"/deals/{deal}/ratings", {"score": 5}, kp)
    t = api_call(b, "POST", f"/deals/{deal}/tracking", {"destination_url": "https://milletbites.example/launch"}, bp)
    url = API + t["tracking"]["path"]
    for ua in ("facebookexternalhit/1.1", "WhatsApp/2.23.20", "Googlebot/2.1"):
        httpx.get(url, follow_redirects=False, headers={"user-agent": ua})
    for _ in range(3):
        human_click(url, 31)
    human_click(url, 32)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/creators/{kp}")
    badge = page.get_by_test_id("trust-badge").first
    expect(badge).to_contain_text("Trust")
    badge.click()
    expect(page.get_by_test_id("trust-reasons")).to_contain_text("completed deal")
    s.snap("Brand sees the creator's trust score and exactly how it is worked out")
    page.goto(f"{WEB}/deals/{deal}")
    expect(page.get_by_test_id("results-stats")).to_contain_text("Real clicks")
    expect(page.get_by_test_id("filtered-clicks")).to_contain_text("5 bot, link-preview or repeat visits were not counted")
    s.snap("Results count 2 real clicks; 3 link previews and 2 repeat taps were filtered out")
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/brands/{bp}")
    expect(page.get_by_test_id("trust-badge").first).to_contain_text("Trust")
    page.get_by_test_id("trust-badge").first.click()
    expect(page.get_by_test_id("trust-reasons")).to_contain_text("Verified by Amplivoca")
    s.snap("Creators see a trust score for brands too, scored the same way")


@journey("T32", "GST tax invoice for the platform fee, payout statement for the creator, monthly spend report with CSV download")
def t32_invoices(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp, kp = b["pids"]["business"], kiran["pids"]["creator"]
    mid = api_call(b, "GET", f"/deals/{deal}", profile=bp)["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, bp)
    api_call(kiran, "POST", f"/milestones/{mid}/evidence", {"description": "Both reels published with #ad and 3 stories", "url": "https://instagram.com/p/gst32"}, kp)
    api_call(b, "POST", f"/milestones/{mid}/approve", {}, bp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/invoices")
    expect(page.get_by_test_id("report-total")).to_contain_text("20,000")
    expect(page.get_by_test_id("invoice-list")).to_contain_text("Tax invoice")
    s.snap("Brand: spend report by month (creator payments, platform fee, GST) and the list of tax invoices")
    with page.expect_download() as dl:
        page.get_by_role("button", name="Download CSV").click()
    assert dl.value.suggested_filename.startswith("amplivoca-spend-")
    page.get_by_test_id("invoice-list").get_by_role("link").first.click()
    expect(page.get_by_test_id("invoice")).to_contain_text("Tax Invoice")
    expect(page.get_by_test_id("invoice-lines")).to_contain_text("CGST @ 9%")
    expect(page.get_by_test_id("in-words")).to_contain_text("Rupees Two Thousand Three Hundred Sixty Only")
    expect(page.get_by_test_id("specimen")).to_be_visible()
    s.snap("Printable GST tax invoice: fee ₹2,000 + CGST ₹180 + SGST ₹180, SAC code, amount in words (specimen on test server)")
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/invoices")
    expect(page.get_by_role("heading", name="Payouts & earnings")).to_be_visible()
    expect(page.get_by_test_id("invoice-list")).to_contain_text("Payout statement")
    s.snap("Creator: payout statements and an earnings report for their own records")


@journey("T33", "Brand lift study: random exposed/control groups, same questions, lift with confidence and cost per verified customer")
def t33_brand_lift(page, s):
    study = {"type": "brand_lift", "brand": "Millet Bites", "exposure_url": "https://instagram.com/p/millet-reel", "exposure_note": "Watch Kiran's 30-second reel about Millet Bites."}
    b, lead, cid = api_recruiting(target=24, study=study)
    bp, lp = b["pids"]["business"], lead["pids"]["lead"]
    api_call(b, "POST", f"/campaigns/{cid}/fund-incentives", {}, bp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/campaigns/new")
    page.get_by_role("button", name="Continue").click()
    page.get_by_label("Research study (optional)").select_option("brand_lift")
    page.get_by_label("Brand or product name").fill("Millet Bites")
    page.get_by_label("Link to the creator post or ad").fill("https://instagram.com/p/millet-reel")
    expect(page.get_by_test_id("study-setup")).to_contain_text("two equal groups")
    s.snap("Brand adds a brand-lift study to a Pulse campaign: brand name and the creator post to test")
    counts = {True: 0, False: 0}
    for i in range(22):
        d = api_participant(f"Tester {i}")
        pp = d["pids"]["participant"]
        part = api_call(d, "POST", f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}, pp)
        api_call(d, "POST", f"/participations/{part['id']}/consent", {}, pp)
        task = next(t for t in api_call(d, "GET", "/tasks", profile=pp)["items"] if t["campaign_id"] == cid)
        exp = task["study"]["watch_first"] is not None
        counts[exp] += 1
        k = counts[exp]
        ans = {"aware": True, "recall": k <= 8, "favourable": 5 if k <= 9 else 4, "intent": 4 if k <= 7 else 3} if exp else \
              {"aware": k <= 4, "recall": k <= 1, "favourable": 4 if k <= 5 else 3, "intent": 4 if k <= 2 else 2}
        api_call(d, "POST", f"/participations/{part['id']}/submit", {"rating": 4, "what_worked": "Quick and simple survey", "what_to_improve": "Show the product price",
                 "evidence": f"Survey completed {uuid.uuid4().hex[:6]}", "study_answers": ans}, pp)
        api_call(lead, "POST", f"/participations/{part['id']}/verify", {"approve": True}, lp)
    ravi = api_participant("Ravi Kumar")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    p2 = ctx2.new_page()
    p2.set_default_timeout(15000)
    browser_as(p2, ravi, "participant")
    p2.goto(f"{WEB}/tasks")
    card = p2.get_by_test_id("tasks")
    card.get_by_role("button", name="Join this task").first.click()
    p2.get_by_role("button", name="I agree — start task").click()
    expect(p2.get_by_test_id("study-questions")).to_contain_text("Have you heard of Millet Bites?")
    s.page = p2
    s.snap("Participant answers the same 4 questions; only the exposed group is shown the post first (group names are never shown)")
    s.page = page
    ctx2.close()
    page.goto(f"{WEB}/campaigns/{cid}")
    page.get_by_role("button", name="report").click()
    expect(page.get_by_test_id("lift-results")).to_contain_text("Brand lift for Millet Bites")
    expect(page.get_by_test_id("lift-aware")).to_contain_text("pts")
    expect(page.get_by_test_id("cost-per-verified")).to_contain_text("₹200")
    s.snap("Results: lift in awareness, recall, liking and purchase intent, with confidence, plus cost per verified customer")


@journey("T34", "Research templates (taste test shown) with proof of use: participant uploads a receipt, lead sees it, brand sees results")
def t34_templates_proof(page, s):
    import io
    from PIL import Image
    b, lead, cid = api_recruiting(target=8, study={"type": "taste", "brand": "Ragi Crunch Bar"}, proof="receipt")
    bp, lp = b["pids"]["business"], lead["pids"]["lead"]
    api_call(b, "POST", f"/campaigns/{cid}/fund-incentives", {}, bp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/campaigns/new")
    page.get_by_role("button", name="Continue").click()
    page.get_by_label("Research study (optional)").select_option("price")
    page.get_by_label("Proof of use (optional)").select_option("receipt")
    expect(page.get_by_test_id("study-setup")).to_contain_text("acceptable price range")
    s.snap("Six ready-made study templates: brand lift, concept, packaging A/B, taste, price check and NPS, plus proof of use")
    sweet = ["Just right", "Too much", "Just right", "Too little", "Just right", "Just right"]
    for i in range(6):
        d = api_participant(f"Taster {i}")
        pp = d["pids"]["participant"]
        part = api_call(d, "POST", f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}, pp)
        api_call(d, "POST", f"/participations/{part['id']}/consent", {}, pp)
        buf = io.BytesIO()
        Image.new("RGB", (300, 400), (240, 240 - i * 9, 220)).save(buf, "JPEG")
        httpx.post(f"{API}/participations/{part['id']}/proof", content=buf.getvalue(), headers={"authorization": f"Bearer {d['access_token']}", "x-role-profile": pp, "content-type": "image/jpeg"}, timeout=15)
        api_call(d, "POST", f"/participations/{part['id']}/submit", {"rating": 4, "what_worked": "Crunchy and filling", "what_to_improve": "A little dry", "evidence": f"Receipt {uuid.uuid4().hex[:6]}",
                 "study_answers": {"liking": 4 if i % 3 else 5, "taste": 4, "sweetness": sweet[i], "salt": "Just right", "texture": "Too hard" if i < 2 else "Just right", "intent": 4 if i % 2 else 3}}, pp)
        api_call(lead, "POST", f"/participations/{part['id']}/verify", {"approve": True}, lp)
    ravi = api_participant("Ravi Kumar")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    p2 = ctx2.new_page()
    p2.set_default_timeout(15000)
    browser_as(p2, ravi, "participant")
    p2.goto(f"{WEB}/tasks")
    p2.get_by_test_id("tasks").get_by_role("button", name="Join this task").first.click()
    p2.get_by_role("button", name="I agree — start task").click()
    expect(p2.get_by_test_id("study-questions")).to_contain_text("The sweetness was")
    receipt = Path("/tmp/t34-receipt.jpg")
    Image.new("RGB", (600, 900), (250, 250, 245)).save(receipt, "JPEG")
    p2.get_by_label("Proof image").set_input_files(str(receipt))
    expect(p2.get_by_test_id("proof-added")).to_be_visible()
    s.page = p2
    s.snap("Participant answers the taste questions and adds a purchase receipt (private to the lead and brand)")
    s.page = page
    ctx2.close()
    lead_page = page.context.browser.new_context(viewport={"width": 1440, "height": 900}).new_page()
    lead_page.set_default_timeout(15000)
    browser_as(lead_page, lead, "lead")
    lead_page.goto(f"{WEB}/campaigns/{cid}")
    lead_page.get_by_role("button", name="participants").click()
    expect(lead_page.get_by_test_id("proof-image").first).to_be_visible()
    s.page = lead_page
    s.snap("Lead checks each receipt before paying; a receipt reused by someone else is flagged")
    s.page = page
    lead_page.context.close()
    page.goto(f"{WEB}/campaigns/{cid}")
    page.get_by_role("button", name="report").click()
    expect(page.get_by_test_id("lift-results")).to_contain_text("Taste test for Ragi Crunch Bar")
    expect(page.get_by_test_id("q-sweetness")).to_contain_text("Just right")
    s.snap("Brand sees the taste results: liking, taste, sweetness/salt/texture 'just right' shares, purchase intent")


@journey("T35", "Risky-claim pre-check before approval, then post-live checks that the post stays up for the agreed days")
def t35_claims_live(page, s):
    b, kiran, deal = api_agreed()
    bp, kp = b["pids"]["business"], kiran["pids"]["creator"]
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    card = page.get_by_test_id("drafts")
    card.get_by_label("Caption").fill("#ad Millet Bites boosts immunity and is India's best snack — 100% natural!")
    expect(card.get_by_test_id("claim-flags")).to_contain_text("Needs proof · Medical or health promise")
    card.scroll_into_view_if_needed()
    s.snap("Creator's caption is checked as they type: health promise needs proof; 'India's best' and '100% natural' need a second look")
    card.get_by_role("button", name="Share draft").click()
    expect(page.get_by_text("Draft shared with the brand")).to_be_visible()
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    v1 = page.get_by_test_id("draft-v1")
    expect(v1.get_by_role("button", name="Approve to post")).to_be_disabled()
    v1.get_by_label("I hold proof for these claims").check()
    v1.scroll_into_view_if_needed()
    s.snap("Brand must confirm it holds proof for high-risk claims before it can approve")
    v1.get_by_label("I hold proof for these claims").uncheck()
    v1.get_by_label("Note to creator").fill("We can't prove the immunity claim. Please remove it and say 'my favourite' instead of 'India's best'.")
    v1.get_by_role("button", name="Ask for changes").click()
    expect(v1).to_contain_text("Changes requested")
    d2 = api_call(kiran, "POST", f"/deals/{deal}/drafts", {"caption": "#ad My favourite exam-week snack: Millet Bites keep me going through revision."}, kp)["items"][0]
    api_call(b, "POST", f"/drafts/{d2['id']}/review", {"approve": True}, bp)
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/deals/{deal}")
    lp = page.get_by_test_id("live-posts")
    lp.get_by_label("Live post link").fill("https://instagram.com/p/millet-live")
    lp.get_by_label("Caption as posted").fill("#ad My favourite exam-week snack: Millet Bites keep me going through revision.")
    lp.get_by_label("Keep it up for (days)").fill("30")
    lp.get_by_role("button", name="Add live post").click()
    expect(lp.get_by_test_id("live-post")).to_contain_text("30 days left")
    lp.scroll_into_view_if_needed()
    s.snap("Creator adds the live link and the caption as posted; it must stay up for 30 days")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    lp = page.get_by_test_id("live-posts")
    lp.get_by_role("button", name="Still up").click()
    expect(lp.get_by_test_id("live-post")).to_contain_text("1 check")
    lp.scroll_into_view_if_needed()
    s.snap("Brand opens the link and records that the post is still up; taking it down early would be recorded and lower the creator's trust score")


@journey("T36", "Notification centre: bell with unread count, panel, jump to the right page, mark all read")
def t36_notifications(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp, kp = b["pids"]["business"], kiran["pids"]["creator"]
    mid = api_call(b, "GET", f"/deals/{deal}", profile=bp)["milestones"][0]["id"]
    api_call(b, "POST", f"/milestones/{mid}/fund", {}, bp)
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/dashboard")
    bell = page.locator("[data-testid=notif-bell]:visible")
    expect(page.locator("[data-testid=notif-count]:visible")).to_be_visible()
    bell.click()
    panel = page.get_by_test_id("notif-panel")
    expect(panel).to_contain_text("has put the payment on hold")
    s.snap("Creator's bell shows unread updates: invitation, terms agreed, payment held")
    panel.get_by_test_id("notif-item").filter(has_text="payment on hold").first.click()
    expect(page).to_have_url(re.compile(f"/deals/{deal}"))
    s.snap("Tapping a notification opens the right Deal Room")
    page.goto(f"{WEB}/notifications")
    expect(page.get_by_test_id("notif-list")).to_contain_text("Terms agreed with")
    page.get_by_role("button", name="Mark all read").click()
    expect(page.locator("[data-testid=notif-count]:visible")).to_have_count(0)
    s.snap("All notifications in one list; 'Mark all read' clears the badge")


@journey("T37", "Prepaid wallet: brand tops up, funds a milestone instantly from the balance, sees the history")
def t37_wallet(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/wallet")
    page.get_by_label("Top up (₹)").fill("25000")
    page.get_by_role("button", name="Add money").click()
    expect(page.get_by_test_id("wallet-balance")).to_contain_text("₹25,000")
    s.snap("Brand tops up the wallet once (simulated on the test server)")
    page.goto(f"{WEB}/deals/{deal}")
    ms = page.get_by_test_id("milestones")
    ms.get_by_role("button", name="Fund milestone").click()
    expect(ms.get_by_test_id("pay-wallet")).to_contain_text("Pay from wallet")
    ms.scroll_into_view_if_needed()
    s.snap("Funding a milestone: pay instantly from the wallet balance or by card/UPI")
    ms.get_by_test_id("pay-wallet").click()
    expect(page.get_by_text("Milestone funded")).to_be_visible()
    page.goto(f"{WEB}/wallet")
    expect(page.get_by_test_id("wallet-history")).to_contain_text("Paid into a milestone")
    expect(page.get_by_test_id("wallet-balance")).to_contain_text("₹2,640")
    s.snap("Wallet history: top-up and the milestone payment, balance ₹2,640 left")


@journey("T38", "Growth loop: brand sees the next step, drafts a creator brief from real customer feedback")
def t38_growth(page, s):
    b, lead, cid = api_recruiting(target=8, study={"type": "taste", "brand": "Ragi Crunch Bar"})
    bp, lp = b["pids"]["business"], lead["pids"]["lead"]
    api_call(b, "POST", f"/campaigns/{cid}/fund-incentives", {}, bp)
    notes = ["Crunchy and filling, great after a run", "Crunchy, not too sweet, filling", "Loved the jaggery taste, crunchy", "Filling snack for kids", "Jaggery sweetness is just right"]
    for i, n in enumerate(notes):
        d = api_participant(f"Loop {i}")
        pp = d["pids"]["participant"]
        part = api_call(d, "POST", f"/campaigns/{cid}/participations", {"device_fingerprint": uuid.uuid4().hex}, pp)
        api_call(d, "POST", f"/participations/{part['id']}/consent", {}, pp)
        api_call(d, "POST", f"/participations/{part['id']}/submit", {"rating": 4, "what_worked": n, "what_to_improve": "A little dry and the pack is hard to open",
                 "evidence": f"Tasted {uuid.uuid4().hex[:6]}", "study_answers": {"liking": 4, "taste": 4, "sweetness": "Just right", "salt": "Just right", "texture": "Just right", "intent": 4}}, pp)
        api_call(lead, "POST", f"/participations/{part['id']}/verify", {"approve": True}, lp)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/dashboard")
    expect(page.get_by_test_id("growth-mini")).to_contain_text("Next:")
    page.goto(f"{WEB}/growth")
    expect(page.get_by_test_id("growth-learn")).to_have_attribute("data-state", "done")
    expect(page.get_by_test_id("growth-brief")).to_have_attribute("data-state", "next")
    s.snap("Growth loop: step 1 done from the taste study; next is a creator brief built from what customers said")
    page.get_by_test_id("growth-brief").get_by_role("link").click()
    expect(page.get_by_test_id("from-feedback")).to_contain_text("Drafted from 5 checked customer answers")
    expect(page.get_by_label("Title")).to_have_value("Creator content for Ragi Crunch Bar")
    s.snap("Brief drafted from feedback: liked themes become keywords; the main concern is called out honestly")


@journey("T39", "Creator rate guide and public portfolio link; brands see typical rates for the creator's size")
def t39_portfolio(page, s):
    b, kiran, deal = api_agreed()
    kp = kiran["pids"]["creator"]
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/profile")
    expect(page.get_by_test_id("rate-guide")).to_contain_text("Per reel")
    card = page.get_by_test_id("portfolio-share")
    card.get_by_label("Portfolio link name").fill(f"kiran-{uuid.uuid4().hex[:6]}")
    card.get_by_role("button", name="Turn on my portfolio link").click()
    expect(card.get_by_test_id("portfolio-link")).to_be_visible()
    card.scroll_into_view_if_needed()
    s.snap("Creator sees a rate guide for their size and turns on a public portfolio link")
    href = card.get_by_test_id("portfolio-link").get_attribute("href")
    page.goto(f"{WEB}{href}")
    expect(page.get_by_test_id("public-portfolio")).to_contain_text("Trust")
    s.snap("Public portfolio (no sign-in): verified accounts, trust score, ratings and featured work — no phone or email")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/creators/{kp}")
    expect(page.get_by_test_id("rate-guide")).to_contain_text("Typical rates for this creator size")
    s.snap("Brand sees typical rates for this creator's audience size before making an offer")


@journey("T40", "Saved shortlists with one-click invite to a brief, and contract templates applied when accepting an offer")
def t40_shortlists_templates(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp = b["pids"]["business"]
    browser_as(page, b, "business")
    kp = kiran["pids"]["creator"]
    page.goto(f"{WEB}/creators/{kp}")
    page.get_by_test_id("save-shortlist").click()
    panel = page.get_by_test_id("shortlist-panel")
    panel.get_by_label("New shortlist name").fill(f"Telugu tech {uuid.uuid4().hex[:4]}")
    panel.locator("button").last.click()
    expect(page.get_by_text("Shortlist created")).to_be_visible()
    s.snap("Brand saves a creator to a new shortlist straight from their profile")
    page.goto(f"{WEB}/shortlists")
    expect(page.get_by_test_id("shortlist-detail")).to_contain_text(kiran["account"]["display_name"])
    expect(page.get_by_test_id("invite-all")).to_be_visible()
    s.snap("Shortlist with rates and bands side by side; invite the whole list to an open brief in one go")
    page.goto(f"{WEB}/templates")
    expect(page.get_by_test_id("template-list")).to_contain_text("Instagram reel package")
    s.snap("Contract templates: Amplivoca starters plus your own saved terms")
    c2 = api_creator("Template Tester", "Food reels in Telugu", ["food"], "Hyderabad", [("instagram", 40_000)])
    brief = api_brief(b)
    inv = api_call(b, "POST", f"/briefs/{brief['id']}/invitations", {"creator_profile": c2["pids"]["creator"]}, bp)
    d2 = api_call(c2, "POST", f"/invitations/{inv['id']}/respond", {"accept": True}, c2["pids"]["creator"])["deal_id"]
    api_call(c2, "POST", f"/deals/{d2}/offers", {"amount": 1_500_000, "scope": "1 reel + 2 stories", "due_on": (datetime.date.today() + datetime.timedelta(days=14)).isoformat()}, c2["pids"]["creator"])
    page.goto(f"{WEB}/deals/{d2}")
    offers = page.get_by_test_id("offers")
    offers.get_by_role("button", name="Accept").click()
    offers.get_by_test_id("use-template").select_option(label="Instagram reel package (starter)")
    expect(offers.get_by_label("Agreed deliverables and acceptance checklist")).to_have_value(re.compile("No posts for directly competing brands for 30 days"))
    offers.scroll_into_view_if_needed()
    s.snap("Accepting an offer: one tap fills deliverables, usage rights, revisions and exclusivity from a template")


@journey("T41", "Offline QR codes: brand adds a QR per placement, downloads it, and sees scans per place")
def t41_qr(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    bp = b["pids"]["business"]
    api_call(b, "POST", f"/deals/{deal}/tracking", {"destination_url": "https://milletbites.example/launch"}, bp)
    res = api_call(b, "POST", f"/deals/{deal}/placements", {"label": "Store counter, Ameerpet"}, bp)
    for i in range(5):
        human_click(API + res["placements"][0]["path"], 40 + i)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/deals/{deal}")
    qr = page.get_by_test_id("qr-placements")
    qr.get_by_label("QR placement name").fill("Event stall, Gachibowli")
    qr.get_by_role("button", name="Add QR code").click()
    expect(qr.get_by_test_id("qr-placement")).to_have_count(2)
    expect(qr.get_by_test_id("qr-image").first).to_be_visible()
    expect(qr.get_by_test_id("qr-placement").first).to_contain_text("5")
    qr.scroll_into_view_if_needed()
    s.snap("Printable QR codes per offline placement, each with its own scan count (store counter: 5 scans)")


@journey("T42", "Amplivoca India Index: anonymised benchmarks, and a brand's own numbers against them")
def t42_index(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    browser_as(page, kiran, "creator")
    page.goto(f"{WEB}/index-report")
    expect(page.get_by_test_id("india-index")).to_contain_text("Amplivoca India Index")
    expect(page.get_by_test_id("index-bands")).to_contain_text("micro")
    s.snap("India Index: creator deal values by audience size, cost per order/click, cost per verified customer, trust rates")
    browser_as(page, b, "business")
    page.goto(f"{WEB}/results")
    expect(page.get_by_test_id("you-vs-index")).to_contain_text("Cost per order")
    page.get_by_test_id("you-vs-index").scroll_into_view_if_needed()
    s.snap("Brand compares its own cost per order, click and verified customer with the index")


@journey("T43", "Team accounts: owner invites a manager by phone; the manager joins, switches into the brand, and can't move money")
def t43_team(page, s):
    b, kiran, deal = api_agreed(amount=2_000_000)
    browser_as(page, b, "business")
    page.goto(f"{WEB}/team")
    mate = "9" + str(uuid.uuid4().int)[:9]
    form = page.get_by_test_id("team-invite-form")
    form.get_by_label("Mobile number").fill(mate)
    form.get_by_label("Role").select_option("manager")
    form.get_by_role("button", name="Send invite").click()
    expect(page.get_by_test_id("team-member")).to_contain_text("Waiting to accept")
    s.snap("Owner invites a teammate (or agency) by phone as a Manager; roles explained alongside")
    ctx2 = page.context.browser.new_context(viewport={"width": 1440, "height": 900})
    p2 = ctx2.new_page()
    p2.set_default_timeout(15000)
    ui_login(p2, mate, "Priya Agency")
    expect(p2.get_by_test_id("team-invites")).to_contain_text("invited you to their team")
    s.page = p2
    s.snap("The teammate signs in with their own number and sees the invitation")
    p2.get_by_role("button", name="Join team").click()
    expect(p2.get_by_text("Joined")).to_be_visible()
    me = p2.evaluate("() => JSON.parse(localStorage.getItem('ubgm.session'))")
    team = next(x for x in me["profiles"] if x.get("team_role") == "manager")
    me["active_profile"] = team["id"]
    p2.evaluate("s => localStorage.setItem('ubgm.session', JSON.stringify(s))", me)
    p2.goto(f"{WEB}/deals/{deal}")
    expect(p2.get_by_test_id("role-switcher")).to_contain_text("manager")
    p2.get_by_test_id("milestone").get_by_role("button", name="Fund milestone").click()
    p2.get_by_test_id("milestone").get_by_role("button", name=re.compile("^Pay ₹")).click()
    expect(p2.get_by_text("Your team role (manager) can't do this")).to_be_visible()
    s.snap("Manager works inside the brand's Deal Room but can't move money — only the owner or an admin can")
    s.page = page
    ctx2.close()


def main():
    current, outdir = sys.argv[1], Path(sys.argv[2])
    order = lambda t: int(t[1:])
    results = []
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        for task, name, fn in JOURNEYS:
            if order(task) > order(current):
                continue
            ctx = browser.new_context(viewport={"width": 1440, "height": 900}, device_scale_factor=1)
            page = ctx.new_page()
            page.set_default_timeout(15000)
            take = task == current  # screenshots for the current task's journeys; regression journeys run without
            s = Shots(page, outdir, task, f"{task}-{len(results)+1:02d}")
            t0 = time.time()
            try:
                fn(page, s if take else Shots(page, Path("/tmp"), task, "reg"))
                res, detail = "pass", ""
            except Exception as e:
                res, detail = "fail", f"{type(e).__name__}: {str(e)[:400]}"
                try:
                    fp = outdir / f"{task}-FAIL-{len(results)+1:02d}.png"
                    page.screenshot(path=str(fp))
                    s.items.append({"file": str(fp), "caption": "Failure state"})
                except Exception:
                    pass
            results.append({"id": f"{task}-E2E-{len([r for r in results if r['task']==task])+1:02d}", "name": name, "task": task,
                            "result": res, "duration": round(time.time() - t0, 2), "detail": detail, "shots": s.items if take or res == "fail" else []})
            ctx.close()
        browser.close()
    print(json.dumps(results))


if __name__ == "__main__":
    main()
