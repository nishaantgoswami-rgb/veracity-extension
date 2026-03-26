# Knowledge Management & Research Tool UX Patterns

Research conducted 2026-03-26. Focused on UX patterns, layouts, and information architecture across modern knowledge management and research tools.

---

## 1. Chat/Conversation + Knowledge Graph Blending

### The Spectrum of Approaches

Tools handling the conversation-to-structure bridge fall on a spectrum from **text-first** to **visual-first**, with the knowledge graph playing different structural roles:

#### Tana: Graph-Under-Outline (Structured-First)
- **Visual metaphor**: Outline editor with a hidden knowledge graph underneath
- **Key innovation**: "Supertags" — typed nodes that add structured fields to any outline item (e.g., tagging a bullet as `#meeting` automatically adds date, attendees, action-items fields)
- **UX pattern**: Users write naturally in an outliner, but the graph silently builds typed relationships. AI can then traverse the graph for multi-hop reasoning ("find all tasks for projects owned by this person")
- **What works**: Zero-friction input (just type in an outline), but structured retrieval. The graph is invisible until you need it
- **What doesn't work**: Steep learning curve for supertags; power-user tool. No visual graph view yet (highly requested)
- **Key quote** (Maggie Appleton): "Tana gives regular folks access to powerful primitives that previously only developers could touch"
- **Differentiator from linked notes**: Linked notes (Roam/Obsidian backlinks) only show that two pages reference each other. Tana adds *types* and *relationships* — the connection between nodes has semantic meaning

#### Notion AI: Chat-Over-Workspace (Q&A Layer)
- **Visual metaphor**: Sparkle button opens a chat panel that searches across your entire workspace
- **Key pattern**: Q&A is a built-in chat interface that surfaces and synthesizes information across pages and databases, returning concise answers with source references
- **UX innovation (Notion 3.0, Sep 2025)**: Autonomous AI Agents that execute multi-step workflows — shift from "AI that suggests" to "AI that executes"
- **Knowledge structure**: Relations connect databases creating relational graphs — tasks to projects, projects to clients. 20+ property types model virtually any data structure
- **What works**: Natural language search across the entire workspace; AI understands OKRs, sprint commitments, campaign goals from the content you've built
- **What doesn't work**: No visual graph; the knowledge graph is implicit in database relations, not surfaced as a navigable structure

#### Mem.ai: AI-First Chat + Notes (Conversational Knowledge)
- **Visual metaphor**: Home screen combining notes, collections, and an AI chat panel
- **Key innovation (Mem 2.0, Oct 2025)**: Complete rebuild with an "agentic AI layer" that can act on your notes, not just retrieve them
- **UX pattern**: Voice capture, smart capture tools, AI chat that proactively surfaces related notes
- **What works**: Lowest friction — speak or type, AI organizes
- **What doesn't work**: Less user control over structure; relies heavily on AI accuracy

#### Heptabase: Visual-First (Spatial Canvas)
- **Visual metaphor**: Infinite whiteboard with cards that can be spatially arranged
- **Knowledge lifecycle model**: Exploring -> Collecting -> Thinking -> Creating -> Sharing — Heptabase bridges all stages in one tool
- **Key UX innovations**:
  - Cards as atomic knowledge units (text, PDFs, highlights, audio/video)
  - Same card can appear on multiple whiteboards (no duplication)
  - Nested whiteboards for hierarchical depth
  - Sections to group cards visually
  - Mindmaps with auto-layout
  - Custom arrows of various styles
  - Spatial algorithms: Card Space-out, Section Auto-grow, Fit-to-content, Tidy Up, Keyboard Navigation
- **Recommended structure**: Two-layer whiteboard — primary parent whiteboards (Projects, Topics, Life) with sub-whiteboards beneath. Most notes go in the second layer
- **What works**: Best tool for "seeing the big picture" of a complex topic; spatial proximity creates meaning
- **What doesn't work**: Can become overwhelming for very large knowledge bases; less effective for quick daily note capture

### Key Insight: The Input/Output Asymmetry
All these tools grapple with a fundamental tension: **input should be low-friction (just type/speak), but output should be highly structured (graph, spatial layout, typed relations)**. The most successful tools make the structuring either invisible (Tana's graph-under-outline) or manual-but-enjoyable (Heptabase's spatial arrangement).

---

## 2. Graph-Based Knowledge Visualization

### What Works

#### Obsidian Graph View
- Fast rendering; scales to hundreds/thousands of notes
- Filters, groups, and graph customization
- Node dragging to isolate connections
- Hover interactions: highlighting connections of hovered node with bubbling animations
- **Local graph view** (page-level): Shows connections for a single note — this is where the real utility lies

#### Logseq Graph
- Similar aesthetics to Obsidian
- N-hop filtering from selected nodes (show connections within N degrees)
- Tag-based and parameter-based filtering
- Pleasant visual interactions

#### TheBrain's Plex Interface
- **Unique 3-relationship model**: Every item has parent, child, and sibling relationships
- **Layout**: Node navigation on left, details of selected item on right
- **Radiant layout**: Force-simulation that lets users expand/collapse parts of the graph arbitrarily and drag items to position them
- **Mobile innovation**: Content and map reimagined as a single scrollable surface — swipe from full-screen plex to full-screen content seamlessly
- **Visual differentiation**: Types provide color and/or icon per node; Tags add small indicator icons on bottom-right of each node
- **What works**: The 3-relationship model (parent/child/sibling) provides enough structure to keep graphs navigable without requiring complex schemas

#### InfraNodus (for Obsidian/Logseq)
- AI-generated insights overlaid on knowledge graphs
- Identifies structural gaps and clusters in your knowledge
- Bridges between isolated clusters

### What Doesn't Work

#### Roam Research Graph
- Visualization is widely considered "unusable" — a "wall of undifferentiated grey confusion"
- Nodes preserve position when interacted with (no responsive layout)
- Despite having the strongest backlinking system, the visual graph provides almost no value
- **Lesson**: A powerful underlying graph structure does NOT automatically produce a useful visualization

#### General Scalability Problem
- **The default global graph view in ALL these tools is unusable for day-to-day work**
- The "hairball problem": too many nodes and edges create an unreadable mess
- **Solution**: Local/page-level graphs are far more useful than global graphs
- Progressive disclosure (show neighbors, then neighbors-of-neighbors) beats showing everything

### Key Insight: Graph Visualization Best Practices (Cambridge Intelligence)
Professional graph visualization (law enforcement, fraud detection, intelligence) has solved many problems that PKM tools still struggle with:

1. **Overcrowding**: Use progressive disclosure — "detail on demand" via interactive zooming, filtering, and clustering
2. **Combos/Grouping**: Combine related nodes into collapsible groups to manage complexity
3. **Smart labels**: Truncation + tooltips; avoid repeating words across nodes
4. **Familiar interactions**: Follow established UI conventions; provide onboarding/tooltips for complex features
5. **Hierarchy through styling**: Size, color, and layouts to highlight important nodes — but don't over-customize
6. **Multiple synchronized views**: Graph + timeline + geospatial map, all linked so selecting in one highlights in others

---

## 3. Investigation & Research-Specific Tools

### Professional Investigation Tools

#### i2 Analyst's Notebook (IBM)
- **Core views**: Association charts (entity relationships), timeline analysis, social network analysis, statistical views (bar charts, histograms, heat matrices)
- **Strength**: Rich layout options for graphical representation of networks
- **UX pattern**: Multiple analysis views of the same data — switch between graph, timeline, and statistical representations
- **Target**: Law enforcement, intelligence, counter-terrorism

#### Maltego
- **Core metaphor**: "Graphs" for visualizing OSINT data
- **Key feature**: "Transforms" — automated data enrichment that expands nodes by querying external data sources
- **Strength**: Data enrichment and discovery; weakly for final analysis
- **UX pattern**: Start with a seed entity, progressively expand the graph through transforms

#### Palantir Gotham
- **Core feature**: Link analysis connecting entities (people, addresses, phone numbers)
- **Strength**: Massive-scale data integration and analysis
- **UX pattern**: Multi-panel workspace with search, graph, timeline, and geospatial views

#### Pattern-of-Life Analysis (Cambridge Intelligence)
- **Multi-view pattern**: Synchronized timeline (KronoGraph) + geospatial map (MapWeave) + network graph (KeyLines/ReGraph)
- **Key UX challenges solved**:
  - Huge datasets: GPU-based rendering for performance at scale
  - Different team workflows: Flexible, customizable visualization
  - "Detail on demand": Responsive drill-down with time-wrapped views (view data by hour across multiple days)
- **Visual metaphor**: "Hybrid graph, timeline and geospatial" — three panels showing the same data from different perspectives, all synchronized

#### Key Layout Pattern: The Investigation Triptych
Professional investigation tools converge on a **three-panel synchronized layout**:
1. **Network/Graph panel**: Entity relationships (who connects to whom)
2. **Timeline panel**: Temporal sequences (when did things happen)
3. **Geospatial panel**: Location context (where did things happen)

Selecting an entity in any panel highlights it in all others. This is the gold standard for investigation UIs.

### AI Research Tools

#### Elicit
- **Visual metaphor**: Table of papers with AI-extracted columns
- **Key UX innovation**: Returns papers in a structured table with default columns (title, authors, AI summary) plus user-defined columns that extract specific data points from dozens/hundreds of papers
- **Progressive disclosure**: Start with paper list -> expand to see AI summaries -> define custom extraction columns for deep analysis
- **Efficiency**: Researchers report 80% time savings on literature review tasks
- **What works**: Structured tabular output from unstructured papers; user-defined extraction schema

#### Consensus
- **Visual metaphor**: "Consensus Meter" showing agreement level across published studies
- **Key UX innovation**: Focus on scientific consensus rather than individual results — shows how much agreement exists on a question
- **Differentiator**: Paper-quality signals (SJR, SciScore) alongside results
- **What works**: Quick, direct answers with confidence levels; great for "what does the science say?" questions

#### DEVONthink
- **Visual metaphor**: Single-window document manager with AI sidebar
- **Key UX innovations (v4)**:
  - Extended sidebar: databases, favorites, smart groups, smart rules, filters
  - Inspectors: metadata, AI assistance, reminders, in-document search
  - Chat assistant as popover or inspector panel — analyzes selected documents
  - "See also" AI that finds document relationships automatically
- **What works**: AI is discreet, supporting in the background rather than being the primary interface; supports multiple AI models (ChatGPT, Claude, Ollama)

---

## 4. Progressive Disclosure in Research UIs

### Four Variants (from LogRocket/UXPin research)

| Type | Mechanism | Best For |
|------|-----------|----------|
| **Conditional** | Reveals options when conditions are met (user input, selections) | Search filters, interactive experiences |
| **Contextual** | Shows most relevant details, reveals more as needed | Decision-making interfaces, pricing |
| **Progressive Enabling** | Disables elements until prerequisites are complete | Authentication flows, guided inputs |
| **Staged (Step-by-Step)** | Sequential steps, one task at a time | Onboarding, multi-step forms |

### Application to Research Tools

#### The Quick Answer -> Deep Research Spectrum

Tools handle this spectrum through distinct modes rather than gradual disclosure:

1. **Perplexity**: Mode selector (Quick Search vs. Pro Search vs. Deep Research) — user explicitly chooses depth level before querying
2. **Elicit**: Start with paper list -> progressively add extraction columns -> build full systematic review
3. **DEVONthink**: Background AI suggestions (passive) -> AI chat inspector (active) -> full document analysis
4. **Maltego**: Seed entity -> progressive graph expansion through transforms

#### The Perplexity "Intention, Not Navigation" Pattern
From the UX analysis of Perplexity's Comet browser: users shift from "where do I go?" to "what do I want?" — the AI rewires cognition from navigation-based to intention-based interaction. Key design principles:
- **Start with synthesis, not automation** — build AI features around information processing first
- **Map intention flows, not user flows** — design for delegation, with traditional navigation as fallback
- **Design trust incrementally** — prove reliability in low-stakes scenarios first
- **Build graceful degradation** — clear pathways back when AI fails

### Key Insight: Progressive Disclosure in Graph Visualization
Cambridge Intelligence's formulation for investigation graphs: **"detail on demand"** — overcrowding is solved not by showing less data but by providing interactive controls (zoom, filter, cluster) that let users progressively reveal complexity. This is more effective than pre-filtering because investigators don't always know what's important until they see it.

---

## 5. Split-View and Multi-Panel Layouts

### Patterns Observed Across Tools

#### The Investigation Triptych (Palantir, i2, Cambridge Intelligence)
- **Three synchronized panels**: Graph + Timeline + Geospatial
- **Interaction**: Cross-highlighting across all panels (select in one, see in all)
- **Strength**: Each panel answers a different question (who/what, when, where)
- **Implementation**: Cambridge Intelligence combines ReGraph + KronoGraph + MapWeave

#### The Inspector Pattern (DEVONthink, Obsidian)
- **Two panels**: Content area + Inspector sidebar
- **Inspector shows**: Metadata, AI suggestions, related documents, properties
- **Strength**: Non-intrusive; the sidebar enhances without overwhelming
- **When to use**: When the primary content needs full attention but supplementary info should be accessible

#### The Canvas + Card Pattern (Heptabase, Scrintal, Kosmik)
- **Two modes**: Zoomed-out canvas view + zoomed-in card editor
- **Transition**: Click card to open inline or in overlay/split-view
- **Scrintal innovation**: Action bar at card level — toggle card appearance, update colors, duplicate, edit titles without leaving canvas view
- **Kosmik innovation**: "Control tower" metaphor — embed other apps (Notion, web pages, Dropbox) directly on the canvas. Users open it in the morning and keep it open all day

#### The Chat + Content Pattern (Notion AI, Mem.ai, DEVONthink 4)
- **Two panels**: Main workspace + AI chat sidebar/popover
- **Chat searches across**: All workspace content and returns answers with source references
- **Strength**: Non-destructive; chat doesn't modify the workspace, just queries it

#### Network Dashboard vs. Traditional Dashboard (Cambridge Intelligence)
- Traditional dashboards: Static grids of charts, often overwhelming, hard to get insight from
- Network analysis dashboards: Interactive graph visualization with ability to explore connections
- **Best practice**: Combine both — use traditional dashboards for metrics/KPIs, network visualization for relationship exploration
- **Three synchronized views**: Network chart (left) + Timeline (bottom) + Detail panel (right)

### The TheBrain Mobile Innovation
- Content and graph map reimagined as a **single scrollable surface** rather than two frames
- Scroll from full-screen graph -> full-screen content with a single finger swipe
- "So simple you won't even notice" — this solved the fundamental mobile challenge of showing both navigation and content

---

## 6. Perplexity Spaces: Deep Dive

### What Spaces Are
Spaces are customizable AI-powered collaboration hubs for organizing, searching, and creating content around specific topics/projects. They evolved from the simpler "Collections" feature.

### How They Work
- **Creation**: Title + Description + AI Model selection + Custom Instructions
- **Organization**: Group Threads (individual query+response conversations) by topic or project
- **File Integration**: Upload PDFs, Word docs, Excel sheets; merge with web search results to create knowledge hubs combining personal data with online sources
- **Custom Instructions**: System-level prompts that apply to every new thread in the Space (formatting, tone, context)
- **Collaboration**: Invite others as viewers or "research partners" who can create threads or ask follow-ups
- **AI Model Selection**: Pro users can choose which model powers responses in each Space

### What Works
- **Persistent context**: Custom instructions eliminate repetitive prompting
- **Mixed sources**: Combining uploaded files with web search creates more grounded, relevant responses
- **Thread organization**: Clear grouping prevents the "cluttered history" problem of regular chatbot use
- **Progressive depth**: Start with Quick Search, escalate to Pro Search, then Deep Research — all within the same Space

### What Doesn't Work
- **No cross-Space connections**: Spaces are silos; insights from one Space don't automatically inform another
- **No visual structure**: Spaces are just lists of threads — no graph, no spatial organization, no relationship visualization
- **Collaboration friction**: File sharing and permission models remain under-optimized for teams
- **No synthesis across threads**: Each thread is independent; there's no mechanism to automatically synthesize findings across multiple threads into a unified knowledge structure
- **Linear thread format**: Within a Space, threads are sequential. There's no way to branch, merge, or create non-linear research paths

### Deep Research Mode (Separate from Spaces)
- Spends 2-4 minutes conducting dozens of searches, reading hundreds of sources
- Generates a dynamic research tree: initial query branches into sub-queries
- Source ranking by E-E-A-T (Experience, Expertise, Authoritativeness, Trustworthiness)
- Conflict resolution: presents weighted consensus views with confidence scores
- Recursive summarization: raw data -> condensed chunks -> cross-linked narrative
- Export to PDF/document or convert to "Perplexity Page" for sharing

### Key Insight: The Missing Layer
Perplexity Spaces solve the "organize my research sessions" problem but NOT the "build cumulative knowledge" problem. Each thread is a one-shot query/response. There's no mechanism for:
- Extracting entities/concepts across threads into a unified graph
- Identifying contradictions or consensus across multiple research sessions
- Building a persistent, evolving model of a research domain

---

## 7. Many Inputs -> One Knowledge Base

### Patterns Observed

#### Pattern 1: Graph-Under-Everything (Tana)
- Every note, task, entity automatically becomes a graph node
- Supertags ensure consistent typing across all inputs
- AI traverses the unified graph for multi-hop queries
- **Key**: The graph is the single source of truth; all inputs feed into it automatically
- **Limitation**: Requires discipline in tagging/typing inputs

#### Pattern 2: The Control Tower (Kosmik)
- Infinite canvas that embeds content from other tools (Notion, web pages, Dropbox)
- Users run other apps directly from within Kosmik's canvas
- **Metaphor**: "Google Maps for information" — spatial organization of everything
- Transclusion: reference the same content in multiple places without duplication
- **Key**: Kosmik is a visual complement to other PKM tools, not a replacement
- "People use Kosmik as a control tower. They open it in the morning and keep it open all day"

#### Pattern 3: AI-Indexed Repository (DEVONthink)
- Import everything (documents, web pages, emails, etc.) into databases
- AI automatically finds connections between documents ("See Also")
- Smart groups and smart rules auto-organize incoming content
- **Key**: The AI does the structuring; users focus on collecting

#### Pattern 4: Agentic Knowledge Base (Enterprise Pattern)
Six emerging patterns from enterprise AI (The New Stack, 2026):
1. **Support knowledge base**: Customer-facing, reducing dependence on human support
2. **Integration knowledge center**: Institutional + situational context for AI agents
3. **Code intelligence base**: Developer knowledge + codebase patterns (LinkedIn: 20% increase in AI coding adoption, 70% drop in issue triage time)
4. **Data engineering knowledge base**: Schema, integration patterns, domain-specific rules
5. **Operational knowledge base**: Runbooks, incident patterns, resolution steps
6. **Federated knowledge graph**: Distributed ownership, standards-based, version-controlled

**Key design principles for agentic KBs**:
- Combine **institutional knowledge** (schemas, patterns, compliance) with **situational context** (prior conversations, configurations, domain terminology)
- Knowledge base keeps AI "inside the lines" — it's not for creativity, it's for accuracy
- Requires continuous update pipelines and data quality processes

#### Pattern 5: Workspace Q&A (Notion AI)
- Multiple users create pages, databases, docs across the workspace
- Q&A chat interface searches across ALL content
- Natural language queries return synthesized answers with references
- **Key**: The knowledge structure is implicit in the workspace organization; AI makes it queryable

### Key Insight: The Structuring Tax
Every "many inputs -> one knowledge base" approach faces the **structuring tax** — the effort required to make unstructured inputs queryable:
- **Tana**: High structuring tax (supertags) but highest retrieval quality
- **DEVONthink**: Low structuring tax (AI auto-structures) but less precise retrieval
- **Notion**: Medium structuring tax (database properties) with good enough retrieval
- **Kosmik**: Spatial structuring (manual arrangement) with visual retrieval
- **Perplexity Spaces**: Near-zero structuring tax but no cross-thread knowledge building

The ideal system would have zero-friction input with high-precision structured retrieval — this remains unsolved.

---

## Cross-Cutting UX Patterns & Design Recommendations

### 1. The Best Visual Metaphors

| Metaphor | Used By | When It Works |
|----------|---------|---------------|
| **Infinite Canvas** | Heptabase, Scrintal, Kosmik, Miro | Complex topics needing spatial reasoning; seeing the "big picture" |
| **Outline + Hidden Graph** | Tana, Roam, Logseq | Fast daily input; structured retrieval without visual overhead |
| **Table/Spreadsheet** | Elicit, Notion databases | Comparative analysis; structured data extraction from multiple sources |
| **Chat + Workspace** | Notion AI, Mem.ai, DEVONthink 4 | Quick answers from existing knowledge; low-friction querying |
| **Synchronized Multi-Panel** | i2, Palantir, Cambridge Intelligence | Professional investigation; temporal + spatial + relational analysis |
| **Consensus Meter** | Consensus | Quick scientific agreement assessment |
| **Research Tree** | Perplexity Deep Research | Showing how an AI agent decomposed and explored a complex question |

### 2. Progressive Disclosure Ladder for Research

From simplest to most complex, research tools should support:
1. **Quick answer**: Single-shot response with sources (Perplexity Quick Search)
2. **Structured results**: Table of relevant items with key attributes (Elicit paper table)
3. **Deep analysis**: Multi-source synthesis with confidence levels (Perplexity Deep Research, Consensus Meter)
4. **Interactive exploration**: Graph/canvas where user can drill into connections (Heptabase, Maltego)
5. **Full workspace**: Persistent, evolving research environment with multiple views (i2, Palantir, DEVONthink)

### 3. The Graph Visualization Rules

From professional investigation tools (Cambridge Intelligence) applied to knowledge management:
- **Never show the full global graph** — it's always a hairball. Start with local context
- **Progressive expansion** > pre-filtering (investigators don't know what matters until they see it)
- **Combos/grouping**: Let users collapse related nodes into meta-nodes
- **Multiple synchronized views** beat a single complex view
- **Styling hierarchy**: Size for importance, color for type, position for relationship — but don't use all three at maximum simultaneously
- **Tooltips + smart labels** > permanent labels (reduce visual noise)

### 4. The Control Tower Pattern
Kosmik's insight is powerful: instead of being yet another note-taking tool, be the **visual integration layer** where all other tools' outputs are arranged spatially. This maps to Veracity's potential role: the investigation workspace that pulls together conversation results into a structured, visual research environment.

### 5. The Structuring Tax Spectrum
Design for the right level of user effort in structuring knowledge:
- **Zero effort** (AI does it): Fastest input, lowest precision (Mem.ai, DEVONthink auto-categorization)
- **Lightweight tagging** (user chooses type): Medium effort, good precision (Tana supertags, Notion properties)
- **Spatial arrangement** (user positions visually): Medium effort, excellent for complex topics (Heptabase, Kosmik)
- **Full schema definition** (user defines relationships): Highest effort, highest precision (custom knowledge graphs, TypeDB)

---

## Sources

### Chat + Knowledge Graph Tools
- [Tana Knowledge Graph](https://tana.inc/knowledge-graph)
- [Tana $25M raise, TechCrunch](https://techcrunch.com/2025/02/03/tana-snaps-up-25m-with-its-ai-powered-knowledge-graph-for-work-racking-up-a-160k-waitlist/)
- [Heptabase Knowledge Lifecycle](https://wiki.heptabase.com/the-knowledge-lifecycle)
- [Heptabase 1.0](https://wiki.heptabase.com/version-one)
- [Notion AI Features 2025](https://kipwise.com/blog/notion-ai-features-capabilities)
- [Notion Q&A Guide](https://www.notion.com/help/guides/get-answers-about-content-faster-with-q-and-a)
- [Notion AI Review 2026](https://max-productive.ai/ai-tools/notion-ai/)
- [Building a Knowledge Garden with Kosmik](https://nesslabs.com/kosmik-featured-tool)
- [Scrintal Visual Knowledge Base Journey](https://blog.scrintal.com/how-we-developed-our-visual-knowledge-base-scrintal-update-2022-2023-1ed7efc31360)

### Graph Visualization
- [Comparing Graph Views: Roam vs Logseq vs Obsidian](https://medium.com/alvistor/comparing-roamresearch-graph-view-with-logseq-and-obsidian-b0c1fd51c2ee)
- [TheBrain: Enabling Ubiquitous Non-Linear Visual Knowledge](https://www.thebrain.com/blog/enabling-ubiquitous-non-linear-visual-knowledge)
- [InfraNodus: PKM Knowledge Graph Insights](https://support.noduslabs.com/hc/en-us/articles/6455436092690)
- [Graph Visualization UX Best Practices - Cambridge Intelligence](https://cambridge-intelligence.com/graph-visualization-ux-how-to-avoid-wrecking-your-graph-visualization/)

### Investigation Tools
- [i2 Analyst's Notebook](https://i2group.com/solutions/i2-analysts-notebook)
- [Maltego](https://www.maltego.com/)
- [Cambridge Intelligence: Link Analysis](https://cambridge-intelligence.com/why-link-analysis/)
- [Cambridge Intelligence: Visual Network Analysis Dashboards](https://cambridge-intelligence.com/visual-network-analysis-dashboards/)
- [Cambridge Intelligence: Pattern-of-Life Analysis](https://cambridge-intelligence.com/pattern-of-life-analysis/)
- [Cambridge Intelligence: Graph Viz UX](https://cambridge-intelligence.com/graph-visualization-ux-how-to-avoid-wrecking-your-graph-visualization/)

### AI Research Tools
- [Elicit vs Consensus Comparison 2026](https://paperguide.ai/blog/elicit-vs-consensus/)
- [DEVONthink 4 AI Features](https://www.devontechnologies.com/apps/devonthink/ai)
- [DEVONthink 4 Review - MacStories](https://www.macstories.net/reviews/ai-adds-a-new-dimension-to-devonthink-4/)

### Perplexity
- [Introducing Perplexity Deep Research (Official)](https://www.perplexity.ai/hub/blog/introducing-perplexity-deep-research)
- [Perplexity Deep Research Explained](https://sahanirakesh.medium.com/perplexity-ai-deep-research-detailed-explanation-guide-baf6fee43ce8)
- [Perplexity Spaces Explained in Depth](https://airespo.com/resources/perplexity-spaces-explained-in-depth/)
- [What Perplexity's AI Browser Reveals About UX's Future](https://uxdesign.cc/what-perplexitys-ai-browser-reveals-about-ux-s-future-d7a702529a4a)
- [Perplexity AI Statistics 2026](https://www.index.dev/blog/perplexity-statistics)

### Progressive Disclosure
- [Progressive Disclosure in UX: Types and Use Cases - LogRocket](https://blog.logrocket.com/ux-design/progressive-disclosure-ux-types-use-cases/)
- [Progressive Disclosure - NN/g](https://www.nngroup.com/articles/progressive-disclosure/)
- [What is Progressive Disclosure? - IxDF](https://ixdf.org/literature/topics/progressive-disclosure)

### Knowledge Base Patterns
- [6 Agentic Knowledge Base Patterns - The New Stack](https://thenewstack.io/agentic-knowledge-base-patterns/)
- [Kumu: What Is Kumu?](https://docs.kumu.io/about-kumu/what-is-kumu)

### Multi-Panel Layout
- [Split View Pattern - Cloudscape Design System](https://cloudscape.design/patterns/resource-management/view/split-view/)
- [Split Views - Apple HIG](https://developer.apple.com/design/human-interface-guidelines/components/layout-and-organization/split-views)
