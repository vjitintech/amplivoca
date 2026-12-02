# Amplivoca — Amplify your brand. Hear the truth. (pilot build)

Website: https://amplivoca.com · Divisions: **Amplivoca Amplify** (creator collaborations) and **Amplivoca Pulse** (campaigns, product testing and customer feedback).

Rust (Axum, SQLx, PostgreSQL 16) API + Next.js 15 web app. Two marketplace divisions —
creator collaborations and campaigns/testing/feedback — on one trust layer: verification,
Deal Room, partner-held payments with a double-entry ledger, disputes and ratings.

> Brand: Amplivoca (domain amplivoca.com secured). Trademark clearance and filing (Classes 9, 35, 36, 42) are still to be done.

## Run locally
```bash
# 1. PostgreSQL 16 on localhost:5432 with a database named ubgm
createdb ubgm
# 2. API (runs migrations on start; dev mode returns OTP codes in responses)
cd backend && cargo run -p server            # http://127.0.0.1:8080/api/v1
# 3. Web
cd frontend && npm install && npm run dev    # http://localhost:3000
```
Dev admin: sign in with `+91 00000 00001` (the OTP is shown on screen in dev mode).

## Configuration
| Variable | Default | Purpose |
| --- | --- | --- |
| DATABASE_URL | postgres://postgres@localhost:5432/ubgm | Database |
| APP_ENV | dev | `dev` returns OTP codes and seeds an admin; use `prod` in production |
| JWT_SECRET, OTP_PEPPER, WEBHOOK_SECRET | dev values | **Must** be set to strong secrets in production |
| RATE_LIMIT_PER_MIN | 600 | Requests per client per minute |
| NEXT_PUBLIC_API_BASE | http://127.0.0.1:8080/api/v1 | Web → API base URL |

## Tests and the test-results PDF
```bash
python3 tools/run_cycle.py T16 "Release candidate"   # static, unit, integration, regression, UI + screenshots
python3 tools/report/build_report.py Test_Results_Report.pdf
```

## Stand-ins to replace before live money
Mock payment provider (`PaymentProvider` trait), dev OTP (DLT-registered SMS needed),
rule-based tag suggestions (LLM later), PostgreSQL search (Meilisearch later).
Indian legal review of the fund flow, terms and privacy notices is required before go-live.
