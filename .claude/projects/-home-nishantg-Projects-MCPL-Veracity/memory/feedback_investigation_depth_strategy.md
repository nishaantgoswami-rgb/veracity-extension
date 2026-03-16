---
name: investigation-depth-distinct-workflows
description: Each investigation depth (Quick/Standard/Deep) is a fundamentally different workflow, not the same pipeline with different parameters
type: feedback
---

Each depth mode needs a completely different strategy — NOT the same pipeline tuned with different knobs.

The three modes are: **Search**, **Research**, **Investigation**.

**Search** = "Is this true?" — Extract claim, 2-3 targeted searches, produce verdict with citations. No LOIs, no agent hierarchy, 3 LLM calls max. Output: verdict card (confirmed/refuted/contested/unverifiable + key sources). Target: 10-30 seconds.

**Research** = "Help me understand this" — Classify query, decompose into 2-4 claims, research each in parallel (evidence for AND against), cross-reference, produce structured analysis. One gather cycle, no re-evaluation loops. Output: structured claim analysis showing evidence mapped to assertions. Target: 2-5 minutes.

**Investigation** = "Leave no stone unturned" — Full agent hierarchy (Chief→Assistant→Junior→Synthesizer→Critic). Multiple gather-analyze cycles, primary source tracing, counter-evidence hunting, narrative mapping, confidence scoring, quality critique. Output: full forensic report with evidence chains, source reliability, narrative landscape, acknowledged gaps. Target: as long as needed (10-30+ min). The organism visualization earns its place HERE.

Veracity's differentiator vs Perplexity/ChatGPT: not speed or source count — **structural reasoning about claims**. Every mode shows what was claimed, what evidence exists, and how it connects. Depth determines how far you trace the chain.

Each mode is a fundamentally different code path, not the same pipeline with different parameters.

**Why:** The current engine runs the same Chief→Assistant→Junior→Synthesizer→Critic pipeline for all three depths, which is why Quick takes an hour doing something that should take 10 seconds. Each depth should be a different code path, not the same code path with different parameter limits.

**How to apply:** When working on the investigation engine, never treat depth as a parameter to the same pipeline. Design distinct strategies per depth. Quick should probably bypass the entire agent hierarchy and just do search+summarize directly.
