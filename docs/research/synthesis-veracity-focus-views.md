# Synthesis: How Veracity's Research Focus and Investigation Focus Views Should Work

> Synthesized from three research documents: researcher workflow findings, investigation workflows & UI patterns, and knowledge tool UX patterns. March 2026.

---

## 1. Universal Patterns Across All Three Research Domains

Five patterns emerge consistently across academic research, investigative journalism, intelligence analysis, and modern knowledge tools. These are not opinions — they are convergent findings from independent domains.

### Pattern 1: The Three-Layer Architecture Is Universal

Every domain separates work into three layers:

| Layer | Academic Research | Investigation | Knowledge Tools |
|-------|-------------------|---------------|-----------------|
| **Collection** | Literature discovery, PDF annotation, highlights | Evidence gathering, source interviews, OSINT capture | Import, clip, capture, voice note |
| **Synthesis** | Synthesis matrix, thematic coding, concept maps | Evidence board, ACH matrix, timeline analysis | Graph view, canvas arrangement, AI extraction |
| **Output** | Published paper (IMRaD), systematic review | Intelligence brief (BLUF), published investigation | Shared page, exported report, knowledge base |

Veracity's Inquiry/Focus architecture maps directly: Inquiries are collection. The Focus knowledge graph is synthesis. Published findings are output.

### Pattern 2: Consolidation Is Dimensionality Reduction

Researchers compress N sources x M ideas into thematic clusters. Investigators compress evidence into hypotheses. Tools compress notes into graphs. The synthesis matrix (sources as rows, themes as columns) appears in every domain under different names:

- Academic: Synthesis Matrix / Literature Matrix
- Intelligence: Analysis of Competing Hypotheses (ACH) diagnosticity matrix
- Journalism: Story structure mapping (narrative hook, scale, evidence, response, impact)

**Recommendation**: The Focus view's primary job is dimensionality reduction — turning many inquiry threads into a navigable thematic structure. The knowledge graph IS the synthesis matrix in graph form.

### Pattern 3: Confidence Must Be First-Class

All three domains demand explicit confidence tracking:

- Academic: GRADE framework (High / Moderate / Low / Very Low)
- Intelligence: Admiralty Code (source reliability A-F, information credibility 1-6)
- Tools: Consensus Meter, source quality signals (E-E-A-T)

This is not optional decoration. It is the difference between "we know this" and "someone said this." Every node and edge in the knowledge graph needs a confidence signal.

### Pattern 4: Organization Flips From Source-Centric to Theme-Centric

The workspace tracks "what did each source say?" The output presents "what do we know about each question?" This flip is the hardest cognitive transition in research and investigation alike. The tool that helps users cross this bridge wins.

- Inquiries are source-centric (each thread explores one question from one angle).
- The Focus view must be theme-centric (what do we know about X, drawing from many inquiries?).

### Pattern 5: Gaps Are As Important As Coverage

Academic systematic reviews report what is NOT known. Intelligence gaps drive collection priorities. InfraNodus identifies structural holes in knowledge graphs. The Focus view must make absence visible, not just presence.

---

## 2. Research Focus View: The Static Knowledge Graph

The Research Focus is a knowledge aggregation point where multiple inquiry threads converge and the user manually enriches the graph through discussion. The graph does not grow on its own.

### Recommended Layout: The Scholar's Desk

**Primary view: Knowledge Graph with Inspector**

```
+------------------------------------------------------------------+
|  [Focus Title]                    [Graph | Matrix | Timeline]    |
+------------------------------------------------------------------+
|                                          |                       |
|                                          |  INSPECTOR PANEL      |
|      KNOWLEDGE GRAPH                     |                       |
|      (local context view)                |  Selected Node:       |
|                                          |  - Summary            |
|      Nodes = entities/concepts           |  - Confidence level   |
|      Edges = relationships               |  - Source inquiries    |
|      Color = type                        |  - Supporting evidence |
|      Opacity = confidence                |  - Contradictions      |
|      Size = evidence density             |  - Related nodes       |
|                                          |                       |
+------------------------------------------------------------------+
|  INQUIRY THREADS BAR                                             |
|  [Inquiry 1] [Inquiry 2] [Inquiry 3] [+ New Inquiry]            |
+------------------------------------------------------------------+
```

### Design Decisions

**1. The graph is the primary surface, NOT a chat view.**

The Research Focus is not a conversation — it is accumulated knowledge. The graph occupies the majority of screen space. This follows Heptabase's insight: spatial arrangement creates meaning. The graph answers "what do we know?" at a glance.

**2. Local graph, never global.**

Following Cambridge Intelligence's rule and the universal lesson from Obsidian/Roam/Logseq: the full global graph is always a hairball. The default view shows the neighborhood of whatever the user last interacted with or searched for. Progressive expansion (click to reveal neighbors) beats showing everything.

**3. The Inspector panel is the detail layer.**

Following DEVONthink 4's pattern: the right panel shows everything about the selected node — its summary, confidence level, which inquiry threads contributed to it, supporting evidence, contradictions, and related nodes. This is progressive disclosure: graph for overview, inspector for depth.

**4. Inquiry threads live at the bottom, not the side.**

Inquiry threads are inputs to the Focus, not peers of it. They appear as a horizontal bar of tabs at the bottom. Clicking one opens the inquiry conversation in a slide-up panel (like a drawer) that overlays the lower portion of the graph. The graph remains visible above, reinforcing that the Focus is the primary artifact and inquiries feed into it.

**5. Three alternative views of the same data.**

The toggle in the top-right switches between:
- **Graph view** — Spatial node-edge visualization (default). Best for seeing relationships and clusters.
- **Matrix view** — Synthesis matrix with themes as columns and source inquiries as rows. Best for systematic comparison. Directly maps to the synthesis matrix pattern from academic research.
- **Timeline view** — Chronological ordering of when knowledge was added and how understanding evolved. Best for seeing the research journey.

These are not separate features. They are different lenses on the same underlying knowledge graph. Selecting a node/cell/event in any view highlights it in the others (the investigation triptych principle, adapted).

**6. Confidence is encoded visually.**

Every node and edge carries a confidence level. This is encoded through opacity:
- High confidence = fully opaque
- Moderate = slightly transparent
- Low = notably transparent
- Speculative = dashed border, highly transparent

This follows the Admiralty Code pattern adapted for a research context. Users should never have to click into a node to know whether it is well-supported or speculative.

**7. Gaps are surfaced proactively.**

The graph should identify and mark structural gaps — areas where the user's questions imply entities or relationships that have no evidence yet. This follows InfraNodus's approach: identify what's missing in the knowledge structure. Gaps appear as ghost nodes (dotted outline, question mark) suggesting "you might want to investigate X."

### What the Research Focus Is NOT

It is not a chat interface. It is not a document. It is a living map of accumulated knowledge that the user builds through inquiry and manual curation. The primary interaction is with the graph and its nodes, not with a text stream.

---

## 3. Investigation Focus View: The Living Organism

The Investigation Focus has the same underlying structure as Research Focus, but the knowledge graph enriches itself autonomously via the Researcher Engine. This changes the UI requirements significantly.

### Recommended Layout: The War Room

**Primary view: Knowledge Graph + Activity Feed + Inspector**

```
+------------------------------------------------------------------+
|  [Focus Title]           [Status: ACTIVE]  [Graph|Matrix|Timeline]|
+------------------------------------------------------------------+
|                                |                                  |
|                                |  ACTIVITY FEED                   |
|    KNOWLEDGE GRAPH             |                                  |
|    (same as Research Focus     |  [3m ago] Engine discovered      |
|     but nodes animate in)      |  new connection: X → Y           |
|                                |  Confidence: Moderate             |
|    NEW: Pulse animation on     |  [Source: auto-enrichment]       |
|    recently-changed nodes      |                                  |
|                                |  [12m ago] Engine found          |
|    NEW: Engine-contributed      |  contradicting evidence for Z    |
|    nodes have a distinct       |  ⚠ Requires review              |
|    visual marker               |                                  |
|                                |  [1h ago] User inquiry #4       |
|                                |  added 3 new entities            |
|                                |                                  |
+-------------------------------|-----------------------------------+
|  INQUIRY THREADS BAR          |  INSPECTOR (same as Research)     |
|  [Inq 1] [Inq 2] [+ New]     |  + Enrichment source attribution |
+------------------------------------------------------------------+
```

### What Differs From Research Focus

**1. The Activity Feed is the defining new element.**

The Investigation Focus has an autonomous engine that continuously discovers, verifies, and connects information. Users need to know what changed and why. The activity feed (right panel, replacing the inspector as default — inspector appears when a node is selected) shows a chronological stream of engine actions:

- New entities discovered
- New connections found
- Contradictions detected
- Confidence upgrades/downgrades
- Gaps identified and being pursued

This follows the intelligence "continuous information intake" pattern: monitoring feeds, alert triggers, periodic synthesis. The feed is the user's window into what the engine is doing.

**2. Investigation lifecycle status is always visible.**

The top bar shows the investigation's state: ACTIVE (leads being pursued), SYNTHESIZING (consolidating), DORMANT (no active leads), or CONCLUDED. This follows the cold case review model: investigations have lifecycle states, and the UI must make the current state explicit.

**3. Engine-contributed vs. user-contributed nodes are visually distinct.**

Nodes added by the autonomous engine have a different visual marker (a small icon or ring) distinguishing them from nodes added through user inquiry threads. This is critical for trust: the user must always know whether a piece of knowledge came from their own exploration or from the engine's autonomous work. It also enables a key workflow: reviewing engine contributions for accuracy.

**4. Review queue for engine contributions.**

A badge counter on the activity feed shows how many engine-contributed items need user review. The engine may discover things, but the user remains the arbiter of what is confirmed vs. speculative. This follows the intelligence principle of separating collection from analysis — the engine collects and proposes, the user validates.

**5. Hypothesis tracking (ACH-lite).**

Investigation Focus includes a hypothesis panel (accessible from the top toggle alongside Graph/Matrix/Timeline) that shows competing explanations the engine is evaluating. Each hypothesis links to supporting and contradicting evidence. This directly implements the Analysis of Competing Hypotheses pattern. Research Focus does not need this because the user is the sole analyst; Investigation Focus needs it because the engine is generating and testing hypotheses autonomously.

**6. The graph pulses.**

Nodes recently changed by the engine have a subtle pulse animation that fades over time (e.g., 30 minutes). This gives the investigation a heartbeat — the user can glance at the graph and immediately see where new activity is happening. When the graph stops pulsing, the investigation may be going dormant.

---

## 4. Many Inquiries to One Focus: The Provenance Problem

This is the most critical design challenge. Multiple inquiry threads feed into a single Focus. The knowledge graph must show where its knowledge came from without drowning in attribution.

### Recommended Approach: Provenance on Demand

**Principle: The graph shows knowledge. Provenance appears on inspection.**

Each node in the knowledge graph is an entity or concept. It does not "belong" to a single inquiry — it may have been mentioned, refined, or contradicted across multiple inquiries. The graph should not visually encode which inquiry contributed each node (this would create visual chaos with 10+ inquiries).

Instead:

**1. Color-coding by entity type, not by source inquiry.**

Nodes are colored by what they ARE (person, organization, concept, event, location — following POLE) not by where they came from. Source provenance is a detail, not the primary organizing principle.

**2. The Inspector panel shows full provenance.**

When a node is selected, the inspector shows:
- Which inquiry threads mentioned this entity
- What each inquiry contributed (quote/summary)
- How confidence changed over time as more inquiries touched it
- For Investigation Focus: which contributions came from the engine vs. user inquiries

This follows the academic pattern of provenance chains: every claim traces back to specific evidence, but the provenance is accessed on demand, not displayed at all times.

**3. Inquiry threads in the bottom bar show contribution indicators.**

Each inquiry tab in the bottom bar shows a small number badge indicating how many nodes in the current graph view were contributed by that inquiry. This gives a quick sense of which inquiries were most productive without cluttering the graph itself.

**4. "Highlight by inquiry" filter mode.**

A filter in the graph toolbar lets the user select one or more inquiry threads and highlight (or isolate) the nodes contributed by those threads. This is a temporary lens, not the default view. It answers "what did Inquiry #3 contribute?" without permanently changing the graph's visual encoding.

**5. Inquiry-to-graph bi-directional navigation.**

Within an inquiry conversation, entities that exist in the Focus knowledge graph are rendered as interactive chips/pills. Clicking one navigates to that node in the graph. Conversely, selecting a node in the graph and clicking "view in inquiry" jumps to the relevant passage in the source inquiry thread. This bidirectional linking is non-negotiable — it is the concrete implementation of provenance chains.

### How New Inquiry Results Enter the Graph

When a user completes an inquiry thread that is linked to a Focus:

1. The system extracts entities and relationships from the inquiry conversation.
2. New entities appear as "pending" nodes in the graph (visually distinct — perhaps a lighter shade or dashed border).
3. The user reviews and confirms which entities and relationships should be incorporated into the graph.
4. Confirmed entities merge into the graph with full provenance tracking.

For Investigation Focus, the engine does this automatically (with the review queue for user validation). For Research Focus, the user always controls what enters the graph.

This follows the Zettelkasten principle: separate collection (inquiry) from curation (graph). Not everything from an inquiry deserves to be in the knowledge graph. The user must process and decide.

---

## 5. What Veracity Should NOT Do

These anti-patterns emerge clearly from the research. Each one has documented failures.

### Anti-Pattern 1: Do Not Show the Global Graph as Default

Every knowledge graph tool that defaults to showing everything produces an unusable hairball. Roam Research's graph view is "a wall of undifferentiated grey confusion." Obsidian users universally report that the global graph is pretty but useless for actual work. The local graph (neighborhood of selected node) is where all the utility lives.

**Rule**: Default to local context. Global graph is an optional view for occasional orientation, never the working view.

### Anti-Pattern 2: Do Not Make Chat the Primary Interface for Focus Views

Perplexity Spaces failed at cumulative knowledge building precisely because they are just lists of chat threads with no synthesis layer. The Focus view's primary interface is the knowledge graph, not a conversation. Inquiries (chats) are inputs to the Focus, not the Focus itself.

**Rule**: The Focus view centers on the accumulated knowledge structure. Chat is an input mechanism, not the primary surface.

### Anti-Pattern 3: Do Not Conflate Collection and Curation

The Zettelkasten's core insight: fleeting notes and permanent notes serve different purposes. Dumping every inquiry result directly into the knowledge graph creates noise. The structuring tax exists for a reason — some friction in the collection-to-graph transition is desirable because it forces the user to think about what matters.

**Rule**: Inquiry results are proposed to the graph, not auto-merged. The user (or, in Investigation Focus, the engine + user review) decides what enters the knowledge graph.

### Anti-Pattern 4: Do Not Show Confidence as Binary

Information is not simply "true" or "false." The Admiralty Code uses a 6x6 matrix. GRADE uses four levels. Consensus uses a meter. Binary confidence (confirmed/unconfirmed) throws away critical nuance that researchers and investigators depend on.

**Rule**: Use at minimum four confidence levels with distinct visual encoding. Source reliability and information credibility are separate dimensions.

### Anti-Pattern 5: Do Not Hide Dead Ends

Intelligence analysis explicitly preserves rejected hypotheses and dead ends. Academic systematic reviews report excluded sources with reasons. Investigation workspaces keep everything, including what did not pan out. Hiding failed paths destroys context for future revisiting.

**Rule**: Dead-end inquiry threads and rejected hypotheses remain accessible (though visually de-emphasized). They are dimmed, not deleted.

### Anti-Pattern 6: Do Not Build Separate Disconnected Views

The investigation triptych pattern (graph + timeline + geospatial, all synchronized) succeeds because selecting in one view highlights in all others. Tools that build separate, unlinked views of the same data force users to mentally reconstruct connections.

**Rule**: All views of Focus data (graph, matrix, timeline) are synchronized. Selection in one view is reflected in all others.

### Anti-Pattern 7: Do Not Ignore the Workspace-to-Output Transition

The hardest moment in research is going from messy workspace to clean output. Most tools support one or the other, not the transition. Bellingcat's innovation was making the workspace partially visible in publication ("show your work"). Veracity should support selective transparency: users can choose which parts of the investigation process to expose in the final output.

**Rule**: Build a "publish" or "share" mode that lets users curate which graph nodes, evidence chains, and findings become the public-facing output — with optional "show your work" transparency for methodology.

---

## 6. Summary of Recommendations

### Research Focus

| Element | Recommendation | Rationale |
|---------|---------------|-----------|
| Primary surface | Knowledge graph (local context) | Spatial reasoning; dimensionality reduction |
| Secondary surface | Inspector panel (right side) | Progressive disclosure; detail on demand |
| Inquiry threads | Bottom bar with tab chips | Inputs feed upward into the graph |
| Alternative views | Graph / Matrix / Timeline toggle | Different lenses on same data |
| Confidence display | Node opacity | Always visible, no click required |
| Gap identification | Ghost nodes with dotted borders | Gaps are findings |
| Provenance | On inspection, not on display | Keeps graph clean; detail on demand |

### Investigation Focus

| Element | Recommendation | Rationale |
|---------|---------------|-----------|
| All Research Focus elements | Inherited | Same foundation |
| Activity feed | Right panel (replaces inspector as default) | Engine transparency; trust building |
| Lifecycle status | Top bar badge | Investigation state awareness |
| Engine vs. user markers | Distinct node indicators | Trust; review workflow |
| Review queue | Badge counter on activity feed | User remains arbiter |
| Hypothesis tracking | Additional view mode | ACH pattern for competing explanations |
| Graph pulse animation | Subtle animation on recent changes | Living organism metaphor; activity awareness |

### Shared Principles

1. Graph is primary, chat is input
2. Local context by default, global on request
3. Confidence is always visible (opacity encoding)
4. Provenance on demand (inspector), not on display (graph)
5. Gaps surfaced proactively
6. All views synchronized
7. Dead ends preserved, de-emphasized
8. Collection and curation are separate steps

---

## Sources

This synthesis draws from:
- `docs/research/researcher-workflow-findings.md` — Academic research workflows, Zettelkasten, synthesis matrices, GRADE confidence, PRISMA flow diagrams
- `docs/research/investigation-workflows-and-ui-patterns.md` — ACH, Admiralty Code, POLE model, evidence boards, cold case review, Bellingcat methodology, i2/Maltego/Palantir UI patterns
- `docs/research/knowledge-tool-ux-patterns.md` — Tana/Notion/Heptabase/Obsidian UX patterns, Cambridge Intelligence graph visualization rules, Perplexity Spaces limitations, progressive disclosure patterns, structuring tax spectrum
