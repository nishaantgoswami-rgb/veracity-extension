# How Researchers Work: Findings for Product Design

## 1. How Researchers Organize Their Work

### The Research Lifecycle

Research follows a non-linear cycle with distinct phases:
1. **Question Formation** — Define the problem, scope, and significance
2. **Literature Discovery** — Find existing work (keyword search, citation chasing, serendipity)
3. **Collection & Annotation** — Gather sources, annotate PDFs, take notes
4. **Synthesis & Analysis** — Find patterns, themes, contradictions across sources
5. **Writing & Argumentation** — Transform synthesis into structured argument
6. **Publishing & Dissemination** — Formal output (papers, reports, presentations)

These phases overlap and loop. A researcher writing a paper may discover a new source that sends them back to step 2.

### Note-Taking Systems

**Zettelkasten ("Slip Box")** — Developed by sociologist Niklas Luhmann, who published 70+ books using it. Core principles:
- **Atomic notes**: One idea per note, written in your own words (not copy-paste)
- **Three note types**:
  - *Fleeting notes*: Quick captures during the day, processed later, mostly discarded
  - *Literature notes*: Per-source summaries — what the source says and why it matters to you
  - *Permanent notes*: Refined ideas that connect to other permanent notes
- **Bottom-up organization**: No pre-defined folder hierarchy. Structure emerges from links between notes
- **Unique IDs + linking**: Every note has an ID; connections create an organic web
- **Index/Structure notes**: Hub notes that curate entry points into clusters of ideas

**Key insight for product design**: The Zettelkasten explicitly separates *collection* (fleeting/literature notes) from *thinking* (permanent notes). The system's power comes from forcing the researcher to process raw material into their own understanding, and then link it.

### How They Manage Multiple Threads

Researchers juggle multiple inquiries simultaneously. Common patterns:
- **Project-based collections**: Groups of sources relevant to a specific question (Zotero collections, Research Rabbit collections)
- **Tagging over folders**: Tags allow a source to belong to multiple threads; folders force single categorization
- **Daily notes**: Many researchers use a daily log (Roam Research, Obsidian daily notes) to capture thoughts as they arise, then link them to relevant projects later
- **Reading queues**: Triaging sources into "must read," "skim," "reference only"

---

## 2. How Researchers Consolidate Information During Research

### Working State Artifacts

The "working state" of research is fundamentally different from the output. Key consolidation tools:

**Synthesis Matrix (Literature Matrix)**
The most common tool for systematic consolidation. Structure:
- Rows = individual sources (papers, books, articles)
- Columns = themes, variables, or research questions
- Cells = what each source says about each theme

This creates a grid that reveals:
- Which themes have strong support vs. gaps
- Where sources agree vs. conflict
- Methodological patterns across studies

**Annotated Bibliography**
A stepping stone between raw collection and synthesis:
- Full citation + 150-300 word summary per source
- Includes: main argument, methodology, key findings, relevance to your question
- Not just descriptive — evaluative (assessing quality, noting limitations)

**Concept Maps / Mind Maps**
Visual representations of how ideas relate:
- Nodes = concepts or claims
- Edges = relationships (supports, contradicts, extends, precedes)
- Used to see the "shape" of a research landscape
- Obsidian's graph view, Roam's knowledge graph, and Connected Papers all offer versions of this

**Thematic Coding**
Borrowed from qualitative research methodology (used in NVivo, Atlas.ti):
1. **Line-by-line coding**: Tag every relevant passage with descriptive codes
2. **Descriptive themes**: Group codes into broader categories
3. **Analytical themes**: Interpret patterns to generate new insights

**Key insight for product design**: Consolidation is fundamentally about *dimensionality reduction*. Researchers take N sources x M ideas and compress them into a manageable set of themes with evidence mappings. The synthesis matrix is the dominant metaphor — it's a structured comparison that makes patterns visible.

### The Consolidation Workflow

```
Raw Sources → Annotations/Highlights → Literature Notes → Synthesis Matrix → Thematic Clusters → Argument Structure → Draft
```

Each step reduces volume and increases interpretation. A researcher might:
1. Highlight 200 passages across 40 papers
2. Distill these into 40 literature notes
3. Map them onto a synthesis matrix with 8 themes
4. Identify 3-4 major thematic clusters
5. Structure an argument around those clusters

---

## 3. How Researchers Present Findings

### Research Paper Structure (IMRaD)

The standard structure for empirical research:
- **Introduction**: What's the problem? Why does it matter? What's the gap?
- **Methods**: How was the question investigated?
- **Results**: What was found? (data, not interpretation)
- **Discussion**: What does it mean? How does it relate to existing work?

### Systematic Review Structure

For synthesizing existing research (most relevant to investigation tools):
- **PRISMA Flow Diagram**: Visual funnel showing how sources were identified, screened, and included/excluded with reasons. Shows the *process* of evidence gathering, not just the results.
- **Evidence Tables**: Structured comparison of included studies (author, year, design, population, intervention, outcomes, quality rating)
- **Forest Plots**: Visual display of effect sizes across studies with confidence intervals — shows agreement/disagreement at a glance
- **Narrative Synthesis**: Thematic discussion of findings organized by theme, not by source
- **Certainty Assessment (GRADE)**: Four levels of confidence in findings:
  - High: Very confident the true effect is close to the estimate
  - Moderate: Moderately confident
  - Low: Limited confidence
  - Very Low: Very little confidence

### Key Presentation Patterns

1. **Lead with the synthesis, not the sources**: Good research outputs are organized by *theme/finding*, not by "Source A said X, Source B said Y." Sources become evidence supporting thematic claims.

2. **Explicit handling of conflict**: When sources disagree, researchers don't pick a winner — they present the disagreement, analyze why it exists (different methods, populations, time periods), and assess which evidence is stronger.

3. **Gaps as findings**: Identifying what is *not* known is as important as what is known. "No studies examined X" is a legitimate and important finding.

4. **Provenance chains**: Every claim traces back to specific evidence. The reader can always ask "how do you know this?" and follow the chain to primary sources.

5. **Confidence gradients**: Findings are presented with varying levels of certainty. "Strong evidence suggests X" vs. "Preliminary findings indicate Y" vs. "It remains unclear whether Z."

**Key insight for product design**: The gap between workspace and output is the gap between *source-organized* and *theme-organized* information. The workspace tracks "what did each source say?" The output presents "what do we know about each question?"

---

## 4. Digital Tools Researchers Use

### Reference Management (Collection Layer)

| Tool | Approach | Key Feature | UI Metaphor |
|------|----------|-------------|-------------|
| **Zotero** | Open-source, local-first | Browser connector auto-captures metadata; built-in PDF reader with annotation; collections + tags | Library / filing cabinet with smart search |
| **Mendeley** | Cloud-first (Elsevier) | Clean UI, integrated PDF annotation; moving to web-only (desktop discontinued) | Clean document manager |
| **Paperpile** | Google Workspace integration | Fast, simple, excellent Google Docs integration | Streamlined bibliography |

### Literature Discovery (Exploration Layer)

| Tool | Approach | Key Feature | UI Metaphor |
|------|----------|-------------|-------------|
| **Connected Papers** | Citation graph visualization | Enter one paper, see a visual graph of similar papers (sized by citation count, positioned by similarity) | Galaxy / constellation map |
| **Research Rabbit** | Collection-based discovery | Add seed papers to a collection; get suggestions; see citation networks; Zotero integration | Rabbit hole / exploration trail |
| **Semantic Scholar** | AI-powered academic search | 200M+ papers indexed; TLDR summaries; citation context | Smart search engine |
| **Elicit** | AI research assistant | Natural language queries; automatic extraction of key findings into tables | Research assistant / spreadsheet |
| **Litmaps** | Citation mapping + monitoring | Seed maps from collections; alerts for new papers; timeline visualization | Living map with alerts |

**Citation-based vs. Semantic-based**: Citation tools (Connected Papers, Research Rabbit, Litmaps) follow the human-created reference network. Semantic tools (Elicit, Consensus) use AI to analyze content. Citation-based tools are generally more reliable; semantic tools are better for initial exploration when you don't know the jargon.

### Knowledge Management (Thinking Layer)

| Tool | Approach | Key Feature | UI Metaphor |
|------|----------|-------------|-------------|
| **Obsidian** | Local-first markdown, graph-based | Bidirectional links; graph view showing note connections; Canvas for spatial layouts; plugin ecosystem | Second brain / knowledge web |
| **Roam Research** | Graph database, networked thought | Bidirectional links as core primitive; daily notes; block-level references; no hierarchy | Fluid knowledge graph |
| **Notion** | Structured workspace, databases | Pages + databases + views; polished output; team collaboration | All-in-one workspace |
| **Logseq** | Open-source, outliner + graph | Combines outliner interface with graph view; local-first | Structured + connected notes |

### Integrated Workflows

The most common researcher stack in 2025-2026:
```
Zotero (collect) → Obsidian (think & write) → Connected Papers/Research Rabbit (discover more)
```

The Zotero-Obsidian pipeline is particularly well-developed:
1. Save sources to Zotero with browser connector
2. Read and annotate PDFs in Zotero
3. Pull annotations + metadata into Obsidian via Zotero Integration plugin
4. Create literature notes in Obsidian linked to the Zotero entry
5. Connect literature notes to permanent notes and project notes
6. Use Obsidian's graph view to see the knowledge landscape

---

## 5. Workspace vs. Final Output

### The Research Workspace (Active Investigation)

**Characteristics:**
- **Messy and associative**: Ideas are connected non-linearly; multiple threads coexist
- **Source-centric organization**: Notes are often organized by "what did I read?" not "what did I learn?"
- **Uncertainty is explicit**: Questions, doubts, and "need to check" markers are everywhere
- **Temporal layering**: Newer insights sit alongside older ones; the researcher's understanding evolves visibly
- **Multiple views**: The same information is accessed through different lenses (by source, by theme, by date, by project)
- **Rich metadata**: Tags, links, annotations, highlights, marginalia, status markers (read/unread, important, needs verification)
- **Private and unpolished**: Abbreviations, shorthand, personal notation

**Visual metaphors that apply:**
- Detective's evidence board (pins, strings, photos, notes)
- Laboratory bench (instruments, samples, notebooks, in-progress experiments)
- Scholar's desk (open books, sticky notes, highlighted printouts, notebooks)

### The Final Output (Published Research)

**Characteristics:**
- **Clean and linear**: Structured argument with clear beginning, middle, end
- **Theme-centric organization**: Organized by what was learned, not what was read
- **Confidence is calibrated**: Claims are qualified with certainty levels
- **Temporal compression**: The journey is invisible; only the destination is shown
- **Single narrative view**: One logical flow, though may have sections/chapters
- **Minimal metadata**: Only citations and references; internal process is hidden
- **Public and polished**: Formal language, complete sentences, proper attribution

**Visual metaphors that apply:**
- Published book or journal article
- Courtroom brief (structured argument with cited evidence)
- Map (clean, authoritative representation of a territory)

### The Gap Between Them

| Dimension | Workspace | Output |
|-----------|-----------|--------|
| Organization | By source / by time | By theme / by argument |
| Completeness | Fragments, gaps, questions | Complete narrative |
| Certainty | Mixed — some solid, some speculative | Calibrated confidence levels |
| Links | Dense, many-to-many | Selective, supporting citations |
| Audience | Self (and collaborators) | External readers |
| Evolution | Living, changing daily | Frozen at publication |
| Navigation | Non-linear, multi-path | Linear, guided |
| Volume | 10-100x more material than output | Compressed, curated |

---

## 6. Patterns for Product Design

### Information Architecture Patterns

1. **Three-layer architecture**: Collection → Synthesis → Output
   - Collection: Raw sources, annotations, highlights (Zotero-like)
   - Synthesis: Working notes, matrices, connections (Obsidian-like)
   - Output: Structured findings, presentations (document-like)

2. **Dual organization modes**: Sources can be viewed both by-source and by-theme. The synthesis matrix is the bridge between these two views.

3. **Progressive disclosure**: Show summary first, reveal detail on demand
   - Level 1: Theme/finding headline with confidence indicator
   - Level 2: Key evidence supporting the finding
   - Level 3: Full source details, methodology, raw quotes

4. **Graph + List hybrid**: Both spatial (graph/map) and linear (list/table) views of the same data. Some insights emerge from spatial relationships; others from structured comparison.

5. **Provenance tracking**: Every synthesized claim links back to its evidence chain. Users can always "drill down" from a finding to the sources that support it.

### Visual Metaphors That Work

1. **The Evidence Board**: Spatial canvas with cards (sources), strings (connections), and clusters (themes). Familiar from detective/investigation metaphors. Obsidian Canvas and Miro use this.

2. **The Knowledge Graph**: Nodes and edges showing how ideas connect. Powerful for seeing clusters and gaps. Obsidian, Roam, and Connected Papers all use this.

3. **The Funnel/Flow**: PRISMA-style visualization showing how broad search narrows to specific findings. Good for showing rigor and process.

4. **The Matrix/Grid**: Synthesis matrix showing sources × themes. Good for systematic comparison. Elicit's tables use this pattern.

5. **The Timeline**: Chronological view of when sources were found and how understanding evolved. Good for showing the research journey.

6. **Confidence Spectrum**: Visual indicators (color, opacity, iconography) showing how certain a finding is. Maps to GRADE framework (high/moderate/low/very low).

### Key Design Principles

1. **Support both divergent and convergent thinking**: Discovery/collection is divergent (cast wide net). Synthesis/writing is convergent (narrow to argument). The tool must support both modes.

2. **Make the implicit explicit**: Researchers naturally form mental models of how sources relate. Tools should externalize these models (graphs, matrices, maps).

3. **Separate collection from curation**: Not everything collected is important. The tool needs a way to mark, filter, and prioritize without deleting.

4. **Enable multiple organizational schemes simultaneously**: Tags (multi-category), links (relationships), folders (projects), timelines (chronology). No single scheme is sufficient.

5. **Show gaps, not just coverage**: Identifying what is *missing* is as valuable as showing what is *found*. Visual tools should make absence visible.

6. **Preserve provenance**: Every claim in the output should be traceable to specific evidence. This is non-negotiable in research contexts.

7. **Support the workspace-to-output transition**: The hardest part of research is going from messy workspace to clean output. Tools that help with this transition (e.g., synthesis matrices, thematic grouping, outline generation) are extremely valuable.

8. **Living documents**: Research is never truly "done." Good tools support ongoing updates, new evidence integration, and version history.

---

## Sources

### Research Organization & Methodology
- [Zettelkasten Academic Toolbox — Graduate Institute Geneva](https://libguides.graduateinstitute.ch/toolbox/zettelkasten)
- [Zettelkasten: The Ultimate Guide for 2025](https://medium.com/@theo-james/zettelkasten-the-ultimate-guide-for-2025-46093a8e9465)
- [Zettelkasten Method for Developers: Digital Implementation (2026)](https://dasroot.net/posts/2026/01/zettelkasten-method-developers-digital-implementation/)
- [How to Take Smart Notes by Sönke Ahrens](https://libguides.graduateinstitute.ch/toolbox/zettelkasten)

### Research Synthesis & Literature Reviews
- [USC Guide: The Literature Review](https://libguides.usc.edu/writingguide/literaturereview)
- [National University: Synthesis and Analysis](https://resources.nu.edu/researchtools/synthesisandanalysis)
- [Johns Hopkins: Synthesize for Literature Review](https://guides.library.jhu.edu/lit-review/synthesize)
- [FIU Writing Center: Synthesis Matrix](https://case.fiu.edu/writingcenter/online-resources/_assets/synthesis-matrix-2.pdf)
- [Raul Pacheco-Vega: Literature Reviews, Annotated Bibliographies, and Conceptual Synthetic Tables](https://www.raulpacheco.org/2017/01/literature-reviews-annotated-bibliographies-and-conceptual-synthetic-tables/)

### Systematic Reviews & Evidence Presentation
- [PRISMA 2020 Flow Diagram](https://www.prisma-statement.org/prisma-2020-flow-diagram)
- [PMC: Writing a Systematic Review and Meta-Analysis](https://pmc.ncbi.nlm.nih.gov/articles/PMC12402582/)
- [Harvard Library: Systematic Reviews and Meta-Analysis](https://guides.library.harvard.edu/meta-analysis)
- [PMC: Methods for Synthesis of Qualitative Research](https://pmc.ncbi.nlm.nih.gov/articles/PMC3224695/)
- [PubMed: Methods for Thematic Synthesis](https://pubmed.ncbi.nlm.nih.gov/18616818/)

### Digital Tools
- [Alexandra Phelan: Zotero & Obsidian Academic Workflow](https://medium.com/@alexandraphelan/an-updated-academic-workflow-zotero-obsidian-cffef080addd)
- [Litmaps vs ResearchRabbit vs Connected Papers (2026)](https://effortlessacademic.com/litmaps-vs-researchrabbit-vs-connected-papers-the-best-literature-review-tool-in-2025/)
- [Connected Papers vs Research Rabbit (2026)](https://papersflow.ai/blog/connected-papers-vs-research-rabbit)
- [Mendeley vs Zotero: Key Differences in 2026](https://qubicresearch.com/mendeley-vs-zotero/)
- [Top 10 Zotero Alternatives for Researchers in 2026](https://www.remio.ai/post/top-10-zotero-alternatives-for-researchers-in-2026)
- [7 Best AI Reference Manager Tools in 2026](https://paperguide.ai/blog/ai-reference-manager-tools/)
- [Best Obsidian Plugins for Zotero Integration](https://www.obsidianstats.com/posts/2025-05-30-zotero-plugins)

### Knowledge Management & Visual Patterns
- [Notion vs Roam Research (2026)](https://toolfinder.co/comparisons/notion-vs-roam-research)
- [Ness Labs: How to Use Roam Research](https://nesslabs.com/roam-research)
- [Obsidian Graph View Help](https://help.obsidian.md/plugins/graph)
- [InfraNodus: AI-Enhanced Knowledge Graph for Obsidian](https://infranodus.com/obsidian-plugin)
- [ResearchRabbit 2025 Revamp](https://aarontay.substack.com/p/researchrabbits-2025-revamp-iterative)

### UI/UX Patterns
- [IxDF: Progressive Disclosure (2026)](https://ixdf.org/literature/topics/progressive-disclosure)
- [LogRocket: Progressive Disclosure Types and Use Cases](https://blog.logrocket.com/ux-design/progressive-disclosure-ux-types-use-cases/)
- [Algolia: Information Density and Progressive Disclosure](https://www.algolia.com/blog/ux/information-density-and-progressive-disclosure-search-ux)
