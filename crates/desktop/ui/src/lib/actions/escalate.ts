/**
 * Escalation Actions
 *
 * Orchestration logic for promoting inquiries to Focus workspaces.
 * Uses the Focus API (not local workspace store).
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { focusStore } from '../stores/focuses.svelte';
import { startEngine } from '../api/researcher-engine';
import { extractEntitiesFromChat, extractEntitiesFromResult, type ProposedEntity, type ProposedRelationship } from '../utils/extractEntities';
import { createKgNode, createKgEdge, extractEntities as extractEntitiesApi } from '../api/focus';
import { createQuestion, fetchQuestions } from '../api/questions';
import type { Inquiry } from '../types/inquiry';
import type { FocusType } from '../types/focus';

/** Phrases that indicate a knowledge gap — matched with word boundaries to avoid false positives. */
const GAP_PATTERNS = [
  /\bnot specified\b/i,
  /\bno information\b/i,
  /\bremains? undisclosed\b/i,
  /\bunclear\b/i,
  /\bunknown\b/i,
  /\bunconfirmed\b/i,
  /\bhas not been\b/i,
  /\bhave not been\b/i,
  /\bnot yet been\b/i,
  /\bnot yet known\b/i,
];

/**
 * Convert a gap-containing claim into a research question.
 * Uses word-boundary matching to avoid false positives like "nuclear" matching "unclear".
 */
function gapClaimToQuestion(claimText: string): string | null {
  for (const pattern of GAP_PATTERNS) {
    if (pattern.test(claimText)) {
      const cleaned = claimText
        .replace(pattern, '')
        .replace(/\*\*/g, '')
        .replace(/\s{2,}/g, ' ')
        .replace(/^[\s,.;:]+/, '')
        .replace(/[\s,.;:]+$/, '')
        .trim();
      // Require meaningful text (at least 15 chars / 3 words)
      if (!cleaned || cleaned.length < 15 || cleaned.split(/\s+/).length < 3) return null;
      return `What are the details on: ${cleaned}?`;
    }
  }
  return null;
}

/**
 * Auto-generate research questions from inquiry queries, engine gaps, and claim scanning.
 * Best-effort: failures are logged but do not propagate.
 */
async function autoGenerateQuestions(inquiry: Inquiry, focusId: string): Promise<void> {
  const questions: string[] = [];
  const seen = new Set<string>();

  // Seed dedup set with existing questions on this focus
  try {
    const existing = await fetchQuestions(focusId);
    for (const q of existing) seen.add(q.question.toLowerCase());
  } catch { /* new focus, no questions yet */ }

  const addQ = (text: string) => {
    const q = text.endsWith('?') ? text : `${text}?`;
    const key = q.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      questions.push(q);
    }
  };

  // 1. Convert each unique user query into a research question
  for (const msg of inquiry.messages) {
    if (msg.kind === 'query') {
      const text = msg.query.trim();
      if (text) addQ(text);
    }
  }

  // 2. Use engine-generated gaps and follow-up questions (highest quality)
  for (const msg of inquiry.messages) {
    if (msg.kind === 'result' && msg.result) {
      const r = msg.result as { gaps?: string[]; follow_up_questions?: string[] };
      if (r.gaps) {
        for (const gap of r.gaps) if (gap.trim()) addQ(gap.trim());
      }
      if (r.follow_up_questions) {
        for (const fq of r.follow_up_questions) if (fq.trim()) addQ(fq.trim());
      }
    }
  }

  // 3. Fallback: scan claim text for gap indicators
  for (const msg of inquiry.messages) {
    if (msg.kind === 'result' && msg.result) {
      const r = msg.result as { claims?: Array<{ text: string }> };
      if (r.claims) {
        for (const claim of r.claims) {
          const q = gapClaimToQuestion(claim.text || '');
          if (q) addQ(q);
        }
      }
    }
  }

  // 4. Create all questions in parallel (each carries explicit position)
  const results = await Promise.allSettled(
    questions.map((q, i) => createQuestion(focusId, q, i))
  );
  const created = results.filter(r => r.status === 'fulfilled').length;
  const failed = results.filter(r => r.status === 'rejected').length;

  if (created > 0) {
    console.log(`[Escalation] Auto-generated ${created} research question(s) for focus ${focusId}`);
  }
  if (failed > 0) {
    console.warn(`[Escalation] ${failed} question(s) failed to create`);
  }
}

export interface EscalationResult {
  focusId: string;
  type: FocusType;
  /** Proposed entities extracted from inquiry messages (for user review). */
  proposedEntities: ProposedEntity[];
  /** Proposed relationships extracted from inquiry messages (for user review). */
  proposedRelationships: ProposedRelationship[];
}

/**
 * Derive a focus title from an inquiry's conversation.
 * Uses the first user query as the title (truncated).
 */
function deriveTitle(inquiry: Inquiry): string {
  const firstQuery = inquiry.messages.find((m: Inquiry['messages'][number]) => m.kind === 'query');
  if (firstQuery && firstQuery.kind === 'query') {
    const text = firstQuery.query;
    return text.length > 60 ? text.slice(0, 57) + '...' : text;
  }
  return inquiry.title || 'Untitled Focus';
}

/**
 * Derive the focus statement from an inquiry's conversation.
 * Combines all user queries for a richer focus string.
 */
function deriveFocusStatement(inquiry: Inquiry): string {
  const queries = inquiry.messages
    .filter((m: Inquiry['messages'][number]) => m.kind === 'query')
    .map((m: Inquiry['messages'][number]) => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Escalate an inquiry to a Research focus.
 * Creates a Focus via the API and links the inquiry.
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find((i: Inquiry) => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('research', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId (local store)
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  // 4. Extract entities and auto-commit to KG
  let proposedEntities: ProposedEntity[] = [];
  let proposedRelationships: ProposedRelationship[] = [];
  try {
    const result = await extractInquiryToKg(inquiry, focus.id, 'research');
    if (result) {
      proposedEntities = result.entities;
      proposedRelationships = result.relationships;
    }
  } catch (e) {
    console.warn('[Escalation] Entity extraction failed (non-fatal):', e);
  }

  // 5. Auto-generate research questions from inquiry + gaps
  try {
    await autoGenerateQuestions(inquiry, focus.id);
  } catch (e) {
    console.warn('[Escalation] Auto-question generation failed (non-fatal):', e);
  }

  return { focusId: focus.id, type: 'research', proposedEntities, proposedRelationships };
}

/**
 * Escalate an inquiry to an Investigation focus.
 * Creates a Focus via the API and links the inquiry.
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find((i: Inquiry) => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('investigation', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  // 4. Extract entities (API auto-commits for investigations)
  try {
    await extractInquiryToKg(inquiry, focus.id, 'investigation');
  } catch (e) {
    console.warn('[Investigation] Entity extraction failed (non-fatal):', e);
  }

  // 5. Start the Researcher Engine on the backend
  try {
    await startEngine(focus.id);
    console.log('[Investigation] Engine started for focus:', focus.id);
  } catch (e) {
    console.error('[Investigation] Failed to start researcher engine:', e);
  }

  return { focusId: focus.id, type: 'investigation', proposedEntities: [], proposedRelationships: [] };
}

/**
 * Link an existing inquiry to an existing focus.
 */
export async function linkInquiryToFocus(inquiryId: string, focusId: string): Promise<void> {
  await focusStore.linkInquiry(focusId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, focusId);
}

/**
 * Unlink an inquiry from its focus.
 */
export async function unlinkInquiry(inquiryId: string): Promise<void> {
  const inquiry = inquiryStore.inquiries.find((i: Inquiry) => i.id === inquiryId);
  if (!inquiry?.workspaceId) return;

  await focusStore.unlinkInquiry(inquiry.workspaceId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, null);
}

/**
 * Check if an inquiry is linked to a focus.
 */
export function isInquiryLinked(inquiryId: string): boolean {
  const inquiry = inquiryStore.inquiries.find((i: Inquiry) => i.id === inquiryId);
  return !!inquiry?.workspaceId;
}

/**
 * Get the linked focus for an inquiry (if any).
 */
export function getLinkedFocus(inquiryId: string) {
  const inquiry = inquiryStore.inquiries.find((i: Inquiry) => i.id === inquiryId);
  if (!inquiry?.workspaceId) return undefined;
  return focusStore.get(inquiry.workspaceId);
}

/**
 * Collect all text content from an inquiry's messages for entity extraction.
 */
function collectInquiryText(inquiry: Inquiry): string {
  const parts: string[] = [];
  for (const msg of inquiry.messages) {
    if (msg.kind === 'query') {
      parts.push(msg.query);
    } else if (msg.kind === 'chat' && msg.text) {
      parts.push(msg.text);
    } else if (msg.kind === 'result' && msg.result) {
      const r = msg.result as { claims?: Array<{ text: string }>; sources?: Array<{ title: string; url: string }> };
      if (r.claims) {
        for (const claim of r.claims) parts.push(claim.text);
      }
      if (r.sources) {
        for (const source of r.sources) parts.push(`${source.title}: ${source.url}`);
      }
    }
  }
  return parts.join('\n\n');
}

/**
 * Map API extraction results into ProposedEntity/ProposedRelationship for the proposal modal.
 */
function apiResultToProposals(
  apiResult: Awaited<ReturnType<typeof extractEntitiesApi>>
): { entities: ProposedEntity[]; relationships: ProposedRelationship[] } {
  const entities: ProposedEntity[] = apiResult.entities.map((e, i) => {
    const score = e.confidence;
    let confidenceLevel: import('../types/focus').ConfidenceLevel;
    if (score >= 0.85) confidenceLevel = 'very_high';
    else if (score >= 0.65) confidenceLevel = 'high';
    else if (score >= 0.4) confidenceLevel = 'medium';
    else confidenceLevel = 'low';

    return {
      tempId: e.id || `api_entity_${i}_${Date.now()}`,
      label: e.label,
      displayName: e.label.length > 60 ? e.label.slice(0, 57) + '...' : e.label,
      nodeType: (e.entity_type as import('../types/focus').KgNodeType) || 'entity',
      confidenceScore: score,
      confidenceLevel,
      sourceText: e.label,
      selected: true,
    };
  });

  const relationships: ProposedRelationship[] = apiResult.relationships.map(r => ({
    fromTempId: r.from_entity,
    toTempId: r.to_entity,
    relationshipType: r.relationship_type,
    confidenceScore: r.confidence,
  }));

  return { entities, relationships };
}

/**
 * Extract entities from an inquiry's messages.
 *
 * Uses the API-driven extraction endpoint (Cognee). Falls back to regex-based
 * extraction from extractEntities.ts if the API is unreachable.
 *
 * @param inquiry - The inquiry to extract from
 * @param focusId - Target focus ID
 * @param focusType - 'research' returns proposals for user review; 'investigation' auto-commits
 */
async function extractInquiryToKg(
  inquiry: Inquiry,
  focusId: string,
  _focusType?: FocusType,
): Promise<{ entities: ProposedEntity[]; relationships: ProposedRelationship[] } | undefined> {
  const text = collectInquiryText(inquiry);
  if (!text.trim()) return undefined;

  // ── Try API-driven extraction first ──
  try {
    const apiResult = await extractEntitiesApi(focusId, text);
    console.log(`[Extract] API returned ${apiResult.entities.length} entities, ${apiResult.relationships.length} relationships`);

    // API auto-commits on the server side for both research and investigation.
    // Return proposals so the UI can show what was added.
    const proposals = apiResultToProposals(apiResult);
    return proposals.entities.length > 0 ? proposals : undefined;
  } catch (apiError) {
    console.warn('[Extract] API extraction failed, falling back to regex:', apiError);
  }

  // ── Fallback: regex-based extraction ──
  let allEntities: ReturnType<typeof extractEntitiesFromChat>['entities'] = [];
  let allRelationships: ReturnType<typeof extractEntitiesFromChat>['relationships'] = [];

  for (const msg of inquiry.messages) {
    if (msg.kind === 'chat' && msg.text) {
      const { entities, relationships } = extractEntitiesFromChat(msg.text, msg.sources || []);
      allEntities.push(...entities);
      allRelationships.push(...relationships);
    } else if (msg.kind === 'result' && msg.result) {
      const { entities, relationships } = extractEntitiesFromResult(msg.result as any);
      allEntities.push(...entities);
      allRelationships.push(...relationships);
    }
  }

  if (allEntities.length === 0) return undefined;

  // Auto-commit for both research and investigation
  const tempToReal = new Map<string, string>();
  for (const entity of allEntities) {
    try {
      const node = await createKgNode(focusId, {
        label: entity.label,
        node_type: entity.nodeType,
        display_name: entity.displayName,
        confidence_score: entity.confidenceScore,
        confidence_level: entity.confidenceLevel,
        provenance_type: 'user',
        provenance_id: inquiry.id,
        metadata: { source_text: entity.sourceText },
      });
      tempToReal.set(entity.tempId, node.id);
    } catch (e) {
      console.warn('[Extract] Failed to create node:', entity.displayName, e);
    }
  }

  for (const rel of allRelationships) {
    const fromId = tempToReal.get(rel.fromTempId);
    const toId = tempToReal.get(rel.toTempId);
    if (fromId && toId) {
      try {
        await createKgEdge(focusId, {
          from_node_id: fromId,
          to_node_id: toId,
          relationship_type: rel.relationshipType,
          confidence_score: rel.confidenceScore,
          provenance_type: 'user',
          provenance_id: inquiry.id,
        });
      } catch (e) {
        console.warn('[Extract] Failed to create edge:', e);
      }
    }
  }

  return undefined;
}
