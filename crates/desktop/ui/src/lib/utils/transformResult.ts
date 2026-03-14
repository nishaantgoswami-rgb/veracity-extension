import type { InvestigationResult } from '../types/investigation';

/**
 * Transform raw backend API data into the frontend InvestigationResult shape.
 *
 * The backend (Python/LLM) returns different field names than the frontend types expect.
 * This maps the raw API data into the shapes our Svelte components consume.
 */
export function transformResult(raw: Record<string, unknown>): InvestigationResult {
  const r = raw as Record<string, any>;

  // Transform claims: backend "evidence" -> frontend "evidence_chain"
  const claims = (r.claims ?? []).map((c: any) => ({
    text: c.text ?? '',
    status: c.status ?? 'unverified',
    confidence: c.confidence ?? 0.5,
    reasoning: c.reasoning,
    evidence_chain: (c.evidence_chain ?? c.evidence ?? []).map((e: any) => ({
      source_url: e.source_url ?? e.source ?? '',
      source_title: e.source_title ?? e.source ?? '',
      excerpt: e.excerpt ?? e.detail ?? '',
      relationship: e.relationship ?? (e.supports === true ? 'supports' : e.supports === false ? 'contradicts' : 'qualifies'),
      confidence: e.confidence ?? 0.5,
    })),
  }));

  // Transform sources: mostly compatible, just ensure source_type maps
  const sources = (r.sources ?? []).map((s: any) => ({
    url: s.url ?? '',
    title: s.title ?? '',
    source_type: s.source_type ?? 'other',
    credibility_indicators: s.credibility_indicators ?? {},
    is_primary: s.is_primary,
    published_date: s.published_date,
    author: s.author,
  }));

  // Transform narratives: backend "name" -> "label", "description" -> "emphasis"
  const narratives = (r.narratives ?? []).map((n: any) => ({
    label: n.label ?? n.name ?? '',
    emphasis: Array.isArray(n.emphasis) ? n.emphasis : (n.description ? [n.description] : []),
    omissions: n.omissions ?? [],
    source_urls: n.source_urls ?? n.sources ?? [],
    language_patterns: n.language_patterns ?? [],
  }));

  // Transform timeline: backend "event" -> "description", "sources" -> "source_urls"
  const timeline = (r.timeline ?? []).map((t: any) => ({
    date: t.date ?? '',
    date_precision: t.date_precision ?? 'approximate',
    description: t.description ?? t.event ?? '',
    source_urls: t.source_urls ?? t.sources ?? [],
    conflicting_dates: t.conflicting_dates,
    confidence: t.confidence ?? 0.5,
  }));

  return {
    investigation_id: r.investigation_id ?? '',
    query: r.query ?? '',
    summary: r.summary ?? '',
    claims,
    sources,
    narratives,
    timeline,
    gaps: r.gaps ?? [],
    follow_up_questions: r.follow_up_questions ?? [],
    phase: r.phase ?? 'complete',
    depth: r.depth ?? 'investigation',
  };
}
