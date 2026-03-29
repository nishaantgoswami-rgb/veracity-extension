/**
 * Escalation Actions
 *
 * Orchestration logic for promoting inquiries to Focus workspaces.
 * Uses the Focus API (not local workspace store).
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { focusStore } from '../stores/focuses.svelte';
import { startEngine } from '../api/researcher-engine';
import { extractEntitiesFromChat, extractEntitiesFromResult } from '../utils/extractEntities';
import { createKgNode, createKgEdge } from '../api/focus';
import type { Inquiry } from '../types/inquiry';
import type { FocusType } from '../types/focus';

export interface EscalationResult {
  focusId: string;
  type: FocusType;
}

/**
 * Derive a focus title from an inquiry's conversation.
 * Uses the first user query as the title (truncated).
 */
function deriveTitle(inquiry: Inquiry): string {
  const firstQuery = inquiry.messages.find(m => m.kind === 'query');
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
    .filter(m => m.kind === 'query')
    .map(m => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Escalate an inquiry to a Research focus.
 * Creates a Focus via the API and links the inquiry.
 *
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('research', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId (local store)
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  // 4. Auto-extract entities from inquiry messages into the KG
  try {
    await extractInquiryToKg(inquiry, focus.id);
  } catch (e) {
    console.warn('[Escalation] Entity extraction failed (non-fatal):', e);
  }

  return { focusId: focus.id, type: 'research' };
}

/**
 * Escalate an inquiry to an Investigation focus.
 * Creates a Focus via the API and links the inquiry.
 *
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('investigation', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  // 4. Start the Researcher Engine on the backend
  try {
    await startEngine(focus.id);
    console.log('[Investigation] Engine started for focus:', focus.id);
  } catch (e) {
    console.error('[Investigation] Failed to start researcher engine:', e);
    // Don't fail the escalation — focus was created, engine can be started manually
  }

  return { focusId: focus.id, type: 'investigation' };
}

/**
 * Link an existing inquiry to an existing focus.
 *
 * @param inquiryId - The ID of the inquiry to link
 * @param focusId - The ID of the target focus
 */
export async function linkInquiryToFocus(inquiryId: string, focusId: string): Promise<void> {
  await focusStore.linkInquiry(focusId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, focusId);
}

/**
 * Unlink an inquiry from its focus.
 *
 * @param inquiryId - The ID of the inquiry to unlink
 */
export async function unlinkInquiry(inquiryId: string): Promise<void> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return;

  await focusStore.unlinkInquiry(inquiry.workspaceId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, null);
}

/**
 * Check if an inquiry is linked to a focus.
 */
export function isInquiryLinked(inquiryId: string): boolean {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  return !!inquiry?.workspaceId;
}

/**
 * Get the linked focus for an inquiry (if any).
 */
export function getLinkedFocus(inquiryId: string) {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return undefined;
  return focusStore.get(inquiry.workspaceId);
}

/**
 * Extract entities from an inquiry's messages and add them to a focus KG.
 * Handles both chat responses (quick_check) and structured investigation results.
 */
async function extractInquiryToKg(inquiry: Inquiry, focusId: string): Promise<void> {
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

  if (allEntities.length === 0) return;

  // Create nodes — map tempId to real server ID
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

  // Create edges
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
}
