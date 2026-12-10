# Case benchmark protocol / 案例基准规范

Status: protocol only; zero validated real case fixtures at initialization.

- Source hierarchy: statutes and applicable rules; official guiding/reference cases; official typical cases; legally accessible arbitration awards and judgments.
- Capture source URL, document identifier, publication and decision dates, jurisdiction, procedure stage, applicable rule versions, anonymized material facts, claim items, evidence controller, disposition, amounts and payment evidence separately.
- Separate facts alleged, facts found, adjudicated entitlement and actual cash received. An unknown value is not zero. A judgment is not a receipt.
- Include rejected, partially supported, successful and conflicting outcomes; deduplicate same dispute across stages; keep all stages in one data split.
- Do not train or tune on the held-out evaluation set. Report amount error on calculable claims, rule/source validity, abstention rate, false certainty, and selection bias.
- Legal expert review required before treating an extracted case as validated. Use synthetic tests for arithmetic boundaries, not as evidence of real-world legal accuracy.
- Never publish personal records or scrape access-restricted systems. Record permissions; prefer anonymized summaries and public source links.

Initial targets (not collected counts): 50-100 curated cases, then expand subject to access, review, and privacy.
