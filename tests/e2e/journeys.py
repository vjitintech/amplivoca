"""UI journeys per task, run with Playwright (headless Chrome). Prints one JSON line of results."""
import json, sys, time, traceback, uuid
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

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
    expect(page.get_by_test_id("roles-card")).to_contain_text("business")
    expect(page.get_by_test_id("roles-card")).to_contain_text("creator")
    s.snap("Dashboard with role-aware setup checklist")
    page.get_by_test_id("role-switcher").click()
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
    onboard(page, ["creator"], "Kiran Varma")
    page.goto(f"{WEB}/profile")
    page.get_by_label("About you and your content").fill("I review budget smartphones and gadgets, and teach coding in Telugu for college students.")
    page.get_by_role("button", name="Suggest tags").click()
    expect(page.get_by_test_id("suggested-tags")).to_contain_text("technology")
    expect(page.get_by_test_id("suggested-tags")).not_to_contain_text("art")
    s.snap("Natural-language bio with suggested tags (user confirms each)")
    page.get_by_test_id("suggested-tags").get_by_role("button", name="technology").click()
    page.get_by_test_id("suggested-tags").get_by_role("button", name="coding").click()
    page.get_by_test_id("tag-picker").get_by_role("button", name="education").click()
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
    ap.reload()
    ap.get_by_test_id("queue").locator("div.p-5", has_text=org).first.get_by_role("button", name="Approve").click()
    expect(ap.get_by_role("status").first).to_contain_text("Approved")
    page.reload()
    expect(page.get_by_test_id("verification-status")).to_contain_text("Verified")
    s.snap("Organisation verified")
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
