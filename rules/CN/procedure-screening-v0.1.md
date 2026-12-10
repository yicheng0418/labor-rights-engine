# CN procedure screening v0.1 / 劳动争议程序分流

Source checked 2026-12-10: https://chinajob.mohrss.gov.cn/h5/c/2022-07-15/356212.shtml (劳动争议调解仲裁法, effective 2008-05-01).
Status: research prototype, pending independent legal review.

| Rule | Statutory basis | Implementation |
|---|---|---|
| CN-PROC-01 | Art.27 | Distinguish ordinary one-year period from unpaid remuneration during an ongoing employment relationship and after termination. |
| CN-PROC-02 | Art.27 | Unresolved interruption or suspension blocks a baseline date; no event-reset computation yet. |
| CN-PROC-03 | Arts.21,28,53 | Filing jurisdiction review, oral application where writing is genuinely difficult, arbitration itself is free. |
| CN-PROC-04 | Art.44 | Eligible claim category, clear rights and obligations, serious livelihood impact absent advance execution: review possibility of applying; tribunal decides; worker may apply without security. |
| CN-PROC-05 | Arts.48,50,51 | Receipt of award triggers urgent review of service date and challenge rights; effective unpaid instrument triggers enforcement review. |

Calendar references use a Gregorian anniversary, clamping leap day to end of month. See Civil Code arts.200-203 https://fjca.miit.gov.cn/zwgk/zcwj/wjfb/art/2020/art_9f0ef44677164c5eb3a5585bf82a07cb.html . Applicability and statutory holiday extensions require separate legal verification. No actual filing deadline is asserted, no time-bar determination, no automatic timeliness guarantee. The 2025 judicial interpretation II art.20 restricts late limitation defenses in specified situations: https://sdcourt.gov.cn/wfzy/442541/442474/43410645/index.html ; not yet implemented.

## Worker-oriented next steps (not implemented in this module)
- Under art.9, check complaint to labor administration for unlawful withholding or underpayment; do not assume complaint replaces arbitration or suspends every deadline.
- Under art.43, consider asking for a partial award where part of the facts is clear; distinct from art.44 advance execution.
- For a worker dissatisfied with an award, arts.48 and 50 generally provide 15 days from receipt for litigation; verify award type, service, party and procedural posture promptly. Do not apply the same rule to employer challenges or other instruments.
- Art.51 enforcement is a separate procedure, not proof of actual receipt.
- Local official channels, complete application documents, verified dates, event chronology, deadline calculation and professional referral need further implementation.

Tests: 12 synthetic cases; not real-world legal validation. All facts, claim category and statutory applicability must be verified outside the engine. Public UI must display uncertainty and recommend timely qualified review, not tell users to wait for an anniversary.
