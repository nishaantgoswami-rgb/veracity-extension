# Investigation Workflows, Methodologies & UI Patterns Research

> Research compiled March 2026. Focus: patterns from investigative journalism, intelligence analysis, OSINT, and law enforcement that can inform digital product UI design.

---

## Table of Contents

1. [How Investigators Organize Ongoing Investigations](#1-how-investigators-organize-ongoing-investigations)
2. [How Investigators Consolidate Information](#2-how-investigators-consolidate-information-the-war-room)
3. [How Investigators Present Findings](#3-how-investigators-present-findings)
4. [Digital Investigation Tools & Their UI Patterns](#4-digital-investigation-tools--their-ui-patterns)
5. [The "Living Investigation" Concept](#5-the-living-investigation-concept)
6. [Workspace vs. Published Investigation](#6-workspace-vs-published-investigation)
7. [Synthesis: UI Design Patterns & Visual Metaphors](#7-synthesis-ui-design-patterns--visual-metaphors)

---

## 1. How Investigators Organize Ongoing Investigations

### 1.1 Intelligence Analysis Frameworks

#### Analysis of Competing Hypotheses (ACH)

Developed by Richards J. Heuer Jr. (CIA, 1970s). The core insight: **focus on disproving hypotheses rather than proving a favored one**.

**The 7-Step Process:**

1. **Identify hypotheses** — Brainstorm ALL possible explanations (group of analysts with different perspectives). Resist anchoring on one "likely" answer.
2. **List evidence** — Gather evidence and arguments (including assumptions and logical deductions) for AND against each hypothesis.
3. **Build the diagnosticity matrix** — A matrix with hypotheses as columns and evidence as rows. For each cell, mark whether evidence is Consistent (C), Inconsistent (I), or Not Applicable (N/A) with the hypothesis.
4. **Refine the matrix** — Remove non-diagnostic evidence (evidence consistent with ALL hypotheses tells you nothing). Add any newly discovered evidence or hypotheses.
5. **Draw tentative conclusions** — The hypothesis with the LEAST inconsistent evidence wins. This is counterintuitive — you're not looking for the most "proven" hypothesis, but the hardest to disprove.
6. **Sensitivity analysis** — Ask: "If this key piece of evidence were wrong, would my conclusion change?" Identify which evidence items your conclusion depends on most.
7. **Report conclusions with alternatives** — Present the winning hypothesis, but also summarize what was rejected and WHY.

**UI Implications:**
- Matrix/grid view is the natural representation
- Evidence-to-hypothesis mapping needs to be bidirectional
- Confidence is expressed through inconsistency counts, not proof counts
- Sensitivity analysis requires "what-if" toggling of evidence items

#### Structured Analytic Techniques (SATs)

Three broad categories (from CIA Tradecraft Primer and RAND Corporation):

| Category | Purpose | Example Techniques |
|----------|---------|-------------------|
| **Diagnostic** | Make assumptions/arguments transparent | Key Assumptions Check, Quality of Information Check, ACH |
| **Contrarian** | Challenge current thinking | Devil's Advocacy, Team A/Team B, Red Hat Analysis |
| **Imaginative** | Generate new insights | Brainstorming, What-If Analysis, Scenarios, Indicators |

**Key Assumptions Check** forces analysts to explicitly list underlying assumptions and test them. This maps to a UI pattern where every conclusion has traceable assumptions that can be challenged.

#### Source & Information Reliability (Admiralty Code / NATO Standard)

A two-dimensional rating system used since WWII:

**Source Reliability (WHO told you):**

| Rating | Label | Description |
|--------|-------|-------------|
| **A** | Reliable | No doubt. History of complete reliability |
| **B** | Usually reliable | Minor doubts. Mostly valid history |
| **C** | Fairly reliable | Doubts exist. Has provided valid info before |
| **D** | Not usually reliable | Significant doubts. Has provided valid info before |
| **E** | Unreliable | History of invalid information |
| **F** | Cannot be judged | Insufficient history to evaluate |

**Information Credibility (WHAT they told you):**

| Rating | Label | Description |
|--------|-------|-------------|
| **1** | Confirmed | Logical, consistent, confirmed by independent sources |
| **2** | Probably true | Logical, consistent, NOT confirmed |
| **3** | Possibly true | Reasonably logical, agrees with some info, not confirmed |
| **4** | Doubtfully true | Not logical but possible, no other info, not confirmed |
| **5** | Improbable | Not logical, contradicted by other information |
| **6** | Cannot be judged | Validity cannot be determined |

**Examples:** A1 = confirmed info from reliable source. F6 = unknown-validity from unknown source. C1 = confirmed info from fairly reliable source.

**UI Implications:**
- Every piece of evidence needs TWO independent ratings
- Visual encoding (color, badge, icon) for at-a-glance reliability
- Ratings should be upgradeable/downgradeable as corroboration arrives
- Critical for distinguishing "we know this" from "someone said this"

### 1.2 OSINT Methodology

From Bellingcat and the broader OSINT community, the core workflow is:

1. **Requirements** — Define what you need to find out (the question)
2. **Collection** — Gather publicly accessible data on the incident
3. **Verification** — Authenticate data (temporal, spatial, digital forensics)
4. **Analysis** — Cross-reference data with other digital records
5. **Dissemination** — Present findings with evidence chains

**Key principle:** "Tools are the flashier side of OSINT, but the real skill is methodology." The workflow emphasizes verification at every step, not just at the end.

**Bellingcat's Verification Approach:**
- Confirm temporal dimension (WHEN did this happen?)
- Confirm spatial dimension (WHERE did this happen?) via geolocation
- Cross-reference with independent digital records
- Use multiple Verification Handbooks (standard, investigative, disinformation)

### 1.3 Investigative Journalism Workflow (GIJN)

The Global Investigative Journalism Network describes a structured process:

1. **Spotting opportunities** — Recognize investigative potential in routine events
2. **Commitment assessment** — Is this story worth pursuing? Is it in the public interest? What's new?
3. **Planning** — Define scope, identify sources, set milestones
4. **Research & reporting** — Keep detailed notes, track findings, assess which findings are supported by which sources
5. **Fact-checking** — Rigorous verification before publication
6. **Publication** — Structured presentation for public consumption

**Key distinction:** Modern investigative journalism employs a "hypothesis and test" method — form a hypothesis, then actively try to disprove it (paralleling ACH).

### 1.4 Lead & Evidence Management Patterns

Across all domains, investigators manage:

| Concept | Description | Tracking Need |
|---------|-------------|---------------|
| **Leads** | Promising directions to pursue | Status (hot/warm/cold), priority, assignment |
| **Sources** | People/documents/systems providing information | Reliability rating, access method, protection level |
| **Evidence** | Verified facts that support/refute hypotheses | Chain of custody, verification status, provenance |
| **Hypotheses** | Competing explanations | Evidence linkage, consistency score, status |
| **Gaps** | What we don't know yet | Priority, potential sources, blocking status |
| **Contradictions** | Conflicting evidence | Resolution status, which sources conflict |
| **Assumptions** | Unstated beliefs underlying analysis | Tested/untested, criticality to conclusion |
| **Timeline** | Chronological ordering of events | Precision (exact/approximate), source |

---

## 2. How Investigators Consolidate Information (The "War Room")

### 2.1 The Evidence Board (Murder Board / Crazy Wall)

**Historical context:** FBI adopted evidence boards in the 1930s-40s (Lindbergh kidnapping: colored markers on maps tracking ransom bill circulation). The metaphor persists because it works.

**Core components of a physical evidence board:**
- **Photographs and images** — Visual representations of people, places, evidence
- **Timelines** — Chronological arrangement of events
- **Maps** — Spatial representation of relevant locations
- **Evidence tags** — Labels with details about relevance
- **Witness statements** — Summaries/excerpts
- **Suspect profiles** — Background, known activities, motives
- **Connection lines** — Visual relationships between elements (the "red string")
- **Notes and annotations** — Additional observations aiding analysis

### 2.2 Why Evidence Boards Work (Cognitive Science)

Four principles explain the effectiveness:

1. **Spatial memory** — We remember WHERE things are on a surface far better than items in a list. The board creates a mental map.
2. **Visual connections** — Literally seeing a string between two entities makes the brain process relationships differently than reading "A is connected to B."
3. **Externalized thinking** — Offloading complex relationships to the board frees cognitive resources for analysis (reduces working memory load).
4. **Non-linear exploration** — Unlike documents that force linear reading, boards support jumping between connections, following hunches and intuitions.

### 2.3 Tracking Confirmed vs. Unconfirmed vs. Contradictory

Intelligence analysts use multiple frameworks:

**The Admiralty Code** (described above) provides the A-F / 1-6 rating system.

**Deductive reasoning in investigations** tests the most plausible explanation against observable traces, with a specific focus on **contradictory facts** — if contradictory traces are found, the explanation must be revised.

**Credibility assessment** in investigations requires weighing believability based on:
- **Corroboration** — Does other evidence support this?
- **Consistency** — Does it contradict other known facts?
- **Plausibility** — Is it reasonable given what we know?
- **Motive** — Does the source have reason to lie/distort?

**Information categorization pattern:**

| Status | Visual Encoding | Meaning |
|--------|----------------|---------|
| Confirmed | Solid / Green | Independently verified by multiple sources |
| Probable | Mostly solid / Blue | Logical, consistent, not independently confirmed |
| Possible | Dashed / Yellow | Reasonably logical, partial agreement |
| Doubtful | Dotted / Orange | Not logical but possible |
| Contradicted | Red / Crossed | Contradicted by other information |
| Unknown | Gray / Question mark | Cannot be evaluated |

### 2.4 Connecting the Dots: POLE Data Model

Used by i2 Analyst's Notebook and law enforcement worldwide:

- **P**eople — Individuals involved or connected
- **O**bjects — Physical/digital items (vehicles, phones, documents, weapons)
- **L**ocations — Places where events occurred or entities are connected
- **E**vents — Things that happened at specific times

Every investigation ultimately maps relationships between these four entity types. This is the fundamental information architecture of investigation.

---

## 3. How Investigators Present Findings

### 3.1 Intelligence Brief Structure

**BLUF (Bottom Line Up Front)** — The dominant format in intelligence:

1. **Bottom Line** — 1-2 sentences: the most important finding. Put this FIRST.
2. **Executive Summary** — Who, what, where, when, why, how. Self-contained — a decision-maker should understand the essentials without reading the full report.
3. **Facts** — Clear presentation of verified data.
4. **Analysis** — What the facts mean in context of the intelligence question.
5. **Implications** — Potential consequences.
6. **Recommendations** — Clear, actionable guidance.
7. **Alternatives considered** — What hypotheses were rejected and why.

**Writing principles:**
- Language must be "as clear, concise, and to-the-point as possible"
- Nothing should be left to interpretation
- Include confidence levels and caveats explicitly
- Separate fact from assessment clearly

**Report types in intelligence:**
- **SALUTE Report** — Size, Activity, Location, Unit, Time, Equipment (tactical)
- **BLUF Report** — Bottom Line Up Front (strategic/executive)
- **INTREPs** — Intelligence Reports (periodic operational updates)
- **INTSUMs** — Intelligence Summaries (aggregated period summaries)

### 3.2 Bellingcat's Investigation Publication Pattern

From the MH17 investigation (73-page open-source evidence report):

**Structure:**
1. Summary of circumstances
2. Presentation of the primary evidence (photos, videos, social media posts)
3. Verification of evidence (geolocation, timestamp analysis, cross-referencing)
4. Alternative scenarios and why they were rejected
5. Identification of individuals involved
6. Conclusion with confidence assessment

**Evidence chain presentation:**
- Each claim is supported by specific, citable evidence
- Evidence is shown visually (annotated screenshots, satellite imagery comparisons, geolocation matches)
- Cross-source verification is made explicit ("the transport route discussed in recorded conversations exactly matches the route along which the missile launcher was filmed")
- The reader can independently verify the evidence

### 3.3 Investigative Journalism Publication Structure

**ProPublica pattern:**
- Investigations often published as **series** (multi-part)
- Focus on systemic issues, not one-off events
- Heavy use of data visualization and interactive elements
- Collaboration with partner news organizations for distribution
- "Key Findings" summary boxes for reader orientation

**Common published investigation structure:**
1. **Narrative hook** — Human story that illustrates the systemic problem
2. **Scale revelation** — Data showing this isn't an isolated case
3. **Evidence presentation** — Documents, data, expert analysis
4. **Response/accountability** — What responsible parties say
5. **Impact/call to action** — What should change

### 3.4 Data Visualization in Published Investigations

Three categories of investigative graphics (from OSINT community):

| Category | Purpose | Examples |
|----------|---------|---------|
| **Hotspots** | Show concentration/density | Heatmaps, choropleth maps |
| **Patterns** | Reveal trends and sequences | Timelines, sparklines, charts |
| **Connections** | Show relationships | Network graphs, link charts |

**Key tools used by investigative journalists:**
- **TimelineJS** — Free, open-source interactive timeline builder
- **Datawrapper** — No-code charting and mapping
- **Flourish** — Interactive data stories
- **D3.js** — Custom interactive visualizations
- **VIS** — Network visualization for mapping companies/individuals (corruption, organized crime)
- **ArcGIS/Storymaps** — Geospatial narrative integration

---

## 4. Digital Investigation Tools & Their UI Patterns

### 4.1 Maltego

**Core metaphor:** Graph/network visualization ("Graphs")

**Key UI patterns:**
- **Transforms** — One-click data enrichment from external sources (Transform Hub)
- **Graph view** — Interactive network visualization of entity relationships
- **Entity-centric** — Everything revolves around typed entities (person, domain, IP, etc.)
- **Progressive disclosure** — Start with one entity, "transform" to discover connections, expand outward

**Strengths:** Exceptional link analysis, revealing hidden connections between people, domains, IPs, social media accounts in interactive graphs.

### 4.2 i2 Analyst's Notebook (IBM)

**Core metaphor:** The analyst's desk — multiple specialized views of the same data.

**Key UI patterns:**
- **Association charts** — Link analysis showing relationships between people and organizations
- **Timeline analysis** — Events displayed chronologically with connections shown
- **Social network analysis** — Group structure and communication pattern visualization
- **Statistical views** — Bar charts, histograms, heat matrices for drill-down
- **Multiple layout options** — Far more graphical representation options than Maltego

**Notable:** i2 is the gold standard in law enforcement/intelligence for link visualization.

### 4.3 Palantir Gotham

**Core metaphor:** Unified workspace connecting multiple analytical modes.

**Key UI patterns:**
- **Object model** — All data is Entities, Events, or Documents
- **Multi-modal workspace** — Geospatial, network, CDR (Call Detail Records) views in one interface
- **Real-time collaboration** — Multiple analysts working on same investigation simultaneously
- **Heatmaps** — Density visualization for geographic patterns
- **Ontology-driven** — Dynamic data model that adapts to the investigation domain

### 4.4 Hunchly

**Core metaphor:** The investigator's evidence locker.

**Key UI patterns:**
- **Passive capture** — Automatically records every webpage visited during investigation
- **Timestamped evidence** — Everything has cryptographic hashing for forensic integrity
- **Tagging & annotation** — Categorize and annotate captured evidence
- **Search across captures** — Find evidence by keyword, URL, or timestamp
- **Case-based organization** — Evidence grouped by investigation/case
- **Export for court** — Legally admissible forensic reports (PDF, HTML, JSON)

### 4.5 Sintelix

**Core metaphor:** Knowledge graph built from unstructured data.

**Key UI patterns:**
- **Entity extraction** — AI identifies people, organizations, locations, dates from text
- **Interactive knowledge graph** — Entities and relationships visualized as a network
- **Timeline view** — Events on a temporal axis
- **Geospatial view** — Entities plotted on maps
- **Cross-source linking** — Same entity recognized across different documents/sources

### 4.6 Cambridge Intelligence (KeyLines / ReGraph / KronoGraph)

**SDK-level toolkits** for building custom investigation UIs. Their taxonomy of link analysis types is instructive:

| Type | Focus | When to Use |
|------|-------|-------------|
| **Network** | Entity relationships | "Who is connected to whom?" |
| **Temporal** | Events over time | "When did connections happen?" |
| **Geospatial** | Location-based | "Where are entities located?" |
| **Fusion** | Combined views | Complex investigations needing all dimensions |

### 4.7 Other Notable Tools

- **Redstrings** — Digital murder board software (infinite canvas, local-first, privacy-focused)
- **Obsidian** — Note-based knowledge graph with Canvas feature (infinite spatial layout), popular for "second brain" investigation tracking
- **OSINT Copilot** (Obsidian plugin) — Uses FollowTheMoney schema for standardized intelligence mapping with AI-assisted entity extraction
- **CrimeWall (Social Links)** — 500+ open sources, automated data processing, flexible visualization
- **IntellyWeave** — AI-powered with GLiNER entity extraction, 3D geospatial, multi-archive research

---

## 5. The "Living Investigation" Concept

### 5.1 Cold Case Review Model

From the National Institute of Justice (Cook County Sheriff's Office methodology):

**Solvability-based prioritization:**
- Each cold case gets a **solvability rating** (1-5): 1 = high solvability, 5 = low probability
- Monthly team meetings where unit members discuss cases as a group
- Cases are reviewed for evidence that could benefit from **new methods**
- Even cases not immediately cleared have evidence **positioned for continuous comparison** against new data

**Key "living investigation" patterns:**
- **Periodic re-evaluation** — Cases are revisited when new techniques/technology emerge
- **Evidence preservation for future analysis** — Even exhausted cases keep evidence for future breakthroughs
- **Cross-case connections** — Reopening one case often closes others (Gacy case reopening closed 11 other cases)
- **Continuous comparison** — Evidence continuously compared against new databases (DNA, biometrics)

### 5.2 What Makes an Investigation "Alive"

An investigation is alive when:

1. **Active leads exist** — There are directions still being pursued
2. **New information is arriving** — Tips, new evidence, new sources
3. **Evidence is being reassessed** — Old evidence examined with new methods/context
4. **Hypotheses are being tested** — Competing explanations actively evaluated
5. **Cross-referencing continues** — New information compared against existing evidence

An investigation goes "cold" when:
- All leads are exhausted
- No new information is arriving
- Available evidence has been fully analyzed with current methods
- But the case is NOT closed — it remains "alive" in a dormant state

### 5.3 Continuous Information Intake

In ongoing investigations (journalism, intelligence, law enforcement):

- **Monitoring feeds** — Automated collection from social media, news, databases
- **Tip management** — Incoming tips classified, prioritized, assigned
- **Alert triggers** — New information matching existing patterns raises flags
- **Periodic synthesis** — Regular "where are we now?" reviews to integrate new information
- **Version tracking** — Investigation state evolves over time; need to see what changed

### 5.4 The Investigation Lifecycle

```
INCEPTION → ACTIVE → [SYNTHESIS → NEW LEADS → ACTIVE]* → CONCLUSION
                ↓                                              ↓
            DORMANT ← ← ← ← ← ← ← ← ← ← ← ← ← ← ← REACTIVATION
           (cold case)                                  (new evidence/methods)
```

Key states:
- **Inception** — Question defined, initial hypotheses formed
- **Active** — Leads being pursued, evidence being gathered
- **Synthesis** — Consolidating what's known, identifying gaps
- **Dormant** — No active leads, but not closed
- **Reactivation** — New evidence or methods trigger renewed investigation
- **Conclusion** — Sufficient evidence to publish/report/prosecute

---

## 6. Workspace vs. Published Investigation

### 6.1 The Working Board

The investigator's workspace is **messy, non-linear, and comprehensive**:

- Contains EVERYTHING: confirmed facts, rumors, hunches, dead ends
- Multiple competing hypotheses visible simultaneously
- Evidence marked with varying confidence levels
- Unanswered questions prominently displayed
- Source reliability tracked alongside each piece of information
- Notes, annotations, TODOs scattered throughout
- Temporal: shows the investigation's evolution, not just current state

**Characteristics:**
- **Inclusive** — Nothing is thrown away; dead ends remain visible
- **Multi-dimensional** — Same data viewed through different lenses (timeline, network, geographic)
- **Private** — Contains sensitive source information, unverified claims
- **Process-oriented** — Shows the METHOD of investigation, not just results
- **Living** — Constantly updated, reorganized, expanded

### 6.2 The Published Investigation

The published output is **curated, linear, and persuasive**:

- Only verified facts and well-supported conclusions
- Single coherent narrative (or clearly structured multi-part series)
- Evidence chains made explicit and independently verifiable
- Confidence levels stated but woven into narrative
- Alternative explanations addressed and dismissed with reasoning
- Sources protected (identities, methods)
- Designed for reader comprehension, not investigator use

**Characteristics:**
- **Exclusive** — Only includes what's necessary for the argument
- **Linear** — Reader follows a designed path through the evidence
- **Public** — All source protection applied, nothing sensitive exposed
- **Product-oriented** — Shows CONCLUSIONS, not the full investigative process
- **Static** — Published at a point in time (though may be updated)

### 6.3 The Gap Between Workspace and Publication

| Dimension | Workspace | Published |
|-----------|-----------|-----------|
| **Content** | Everything collected | Curated subset |
| **Structure** | Network/graph | Narrative/timeline |
| **Confidence** | Per-item ratings (A1-F6) | Woven into prose ("evidence strongly suggests...") |
| **Hypotheses** | Multiple, competing | One conclusion (alternatives addressed) |
| **Sources** | Identified, rated | Protected |
| **Dead ends** | Preserved, visible | Omitted or briefly mentioned |
| **Questions** | Prominent | Answered or flagged as open |
| **Navigation** | Non-linear, exploratory | Linear, guided |
| **Updates** | Continuous | Point-in-time (with possible follow-ups) |

### 6.4 Bellingcat's Bridge

Bellingcat is notable for making the WORKSPACE partially visible in their publications:
- They show their geolocation methodology (how they verified a location)
- They publish annotated satellite imagery comparisons
- They make evidence independently verifiable
- This transparency IS the product — it's what gives open-source investigations credibility

This suggests a design opportunity: **allowing selective "show your work"** that bridges the workspace and publication modes.

---

## 7. Synthesis: UI Design Patterns & Visual Metaphors

### 7.1 Recurring Visual Metaphors

| Metaphor | Domain Origin | What It Represents | Digital Translation |
|----------|--------------|-------------------|-------------------|
| **Evidence Board** | Law enforcement | Spatial organization + connections | Infinite canvas with nodes and edges |
| **The Matrix** | Intelligence (ACH) | Evidence vs. hypotheses | Interactive grid/table with cell-level annotations |
| **The Timeline** | All domains | Temporal ordering of events | Zoomable horizontal timeline |
| **The Map** | OSINT/military | Spatial relationships | Interactive map with entity overlays |
| **The Dossier** | Intelligence | Comprehensive entity profile | Card/detail view with linked evidence |
| **The Brief** | Intelligence/journalism | Synthesized conclusions | BLUF-formatted summary view |
| **The Graph** | All domains | Relationship networks | Force-directed or hierarchical graph |

### 7.2 Information Architecture Patterns

**Pattern 1: Multi-View Investigation**
Same underlying data, multiple views:
- **Board view** — Spatial canvas (murder board metaphor)
- **Timeline view** — Chronological events
- **Graph view** — Entity relationships
- **Map view** — Geographic context
- **Matrix view** — Evidence vs. hypotheses (ACH)
- **Brief view** — Synthesized findings (BLUF format)

**Pattern 2: Entity-First Architecture**
Everything connects to typed entities (POLE model):
- People (with profiles, relationships, reliability ratings)
- Objects (documents, evidence items, artifacts)
- Locations (places, addresses, coordinates)
- Events (dated occurrences linking people/objects/locations)

**Pattern 3: Progressive Disclosure**
Start simple, reveal complexity on demand:
1. Central question/entity
2. Immediate connections
3. Expand outward
4. Pattern recognition
5. Reorganize for clarity

**Pattern 4: Dual-Track Confidence**
Every piece of information carries two independent ratings:
- Source reliability (WHO — A through F)
- Information credibility (WHAT — 1 through 6)
- Visual encoding must communicate both at a glance

**Pattern 5: Workspace/Publication Duality**
Two distinct modes of the same investigation:
- **Workspace** — Everything, messy, private, multi-hypothesis
- **Publication** — Curated, narrative, public, single-conclusion
- **Bridge** — "Show your work" selective transparency

### 7.3 Critical UI Components

Based on cross-domain analysis, a digital investigation product needs:

1. **Evidence Collector** — Capture and tag evidence from any source (like Hunchly)
2. **Entity Registry** — Typed entities with profiles and relationship mappings (like POLE)
3. **Hypothesis Tracker** — ACH-style matrix for competing explanations
4. **Connection Mapper** — Visual graph of relationships (like Maltego/i2)
5. **Timeline Builder** — Chronological event sequencing with evidence linkage
6. **Confidence Annotator** — Admiralty Code-style dual ratings on all information
7. **Gap Identifier** — What don't we know? What questions remain?
8. **Synthesis Engine** — BLUF-formatted summary generation
9. **Provenance Chain** — Full audit trail from raw source to conclusion
10. **Board/Canvas** — Freeform spatial organization (the murder board)

### 7.4 Key Design Principles

1. **Show confidence, not just content** — Every fact should visually communicate how confident we are and why.
2. **Support non-linear exploration** — Investigators don't think linearly. The UI must support jumping between connections.
3. **Separate fact from interpretation** — Clear visual distinction between "what we know" and "what we think it means."
4. **Make dead ends visible** — Preserving rejected paths is as important as showing active ones.
5. **Enable "what if" thinking** — Toggling evidence items, testing assumptions, exploring alternative hypotheses.
6. **Bridge workspace and presentation** — Allow selective "show your work" to build credibility.
7. **Support the investigation lifecycle** — From inception through active work to dormancy and possible reactivation.
8. **Multiple coordinated views** — Same data viewable as graph, timeline, map, matrix, board, or brief.
9. **Continuous integration of new information** — Alert patterns, monitoring feeds, tip management.
10. **Forensic integrity** — Timestamps, provenance, version history for all evidence.

---

## Sources

### Intelligence Analysis
- [Analysis of Competing Hypotheses - Wikipedia](https://en.wikipedia.org/wiki/Analysis_of_competing_hypotheses)
- [ACH Practical Framework - SOS Intelligence](https://sosintel.co.uk/mastering-the-analysis-of-competing-hypotheses-ach-a-practical-framework-for-clear-thinking/)
- [ACH Ultimate Technique - Kraven Security](https://kravensecurity.com/analysis-of-competing-hypotheses/)
- [Intelligence Source and Information Reliability (Admiralty Code) - Wikipedia](https://en.wikipedia.org/wiki/Intelligence_source_and_information_reliability)
- [Report Writing for Intelligence - SpecialEurasia](https://www.specialeurasia.com/2024/11/27/report-writing-for-intelligence/)
- [BLUF Framework in Intelligence - SpecialEurasia](https://www.specialeurasia.com/2023/05/11/report-writing-bluf-intelligence/)
- [Structured Analytical Techniques - HelloInfo](https://helloinfo.global/blog/structured-analytical-techniques)
- [CIA Tradecraft Primer - CIA.gov](https://www.cia.gov/resources/csi/static/Tradecraft-Primer-apr09.pdf)

### Investigation Tools
- [i2 Analyst's Notebook - i2 Group](https://i2group.com/solutions/i2-analysts-notebook)
- [Link Analysis & Visualization - i2 Group](https://i2group.com/articles/what-is-link-analysis-and-link-visualization)
- [Link Analysis Guide - Cambridge Intelligence](https://cambridge-intelligence.com/why-link-analysis/)
- [Palantir Gotham](https://www.palantir.com/platforms/gotham/)
- [Hunchly OSINT Tool Guide](https://www.webasha.com/blog/hunchly-osint-tool-how-to-capture-preserve-and-organize-digital-evidence-for-online-investigations)
- [Sintelix OSINT Tools](https://sintelix.com/best-osint-tools/)
- [OSINT Copilot Plugin](https://github.com/Probe-Point-Analytics-LLC/Obsidian-OSINT-Copilot-plugin)
- [Redstrings Murder Board Software](https://redstrings.app/blog/what-is-a-murder-board/)

### OSINT & Investigative Journalism
- [Bellingcat Online Investigation Toolkit](https://bellingcat.gitbook.io/toolkit)
- [Bellingcat MH17 Open Source Evidence](https://www.bellingcat.com/news/uk-and-europe/2015/10/08/mh17-the-open-source-evidence/)
- [GIJN Introduction to Investigative Journalism](https://gijn.org/resource/introduction-investigative-journalism/)
- [GIJN Visualization Tools](https://gijn.org/resource/visualization-tools/)
- [ProPublica Series](https://www.propublica.org/series)

### Evidence Boards & Visual Investigation
- [Evidence Board - Wikipedia](https://en.wikipedia.org/wiki/Evidence_board)
- [Murder Board Visual Guide - Redstrings](https://redstrings.app/blog/what-is-a-murder-board/)
- [Crime Boards in Investigations - Community Learning](https://blog.commlearning.com/from-clues-to-connections-the-power-of-crime-boards-in-investigations/)

### Cold Cases & Living Investigations
- [NIJ: Applying Modern Methods to Cold Cases](https://nij.ojp.gov/topics/articles/applying-modern-investigation-methods-solve-cold-cases)
- [NIJ: Best Practices for Cold Case Investigations](https://nij.ojp.gov/topics/articles/expert-panel-issues-new-best-practices-guide-cold-case-investigations)

### Knowledge Management
- [Graph-Based Intelligence Analysis - Linkurious](https://linkurious.com/blog/graph-based-intelligence-analysis/)
- [OSINT Copilot - FollowTheMoney Schema](https://github.com/Probe-Point-Analytics-LLC/Obsidian-OSINT-Copilot-plugin)
