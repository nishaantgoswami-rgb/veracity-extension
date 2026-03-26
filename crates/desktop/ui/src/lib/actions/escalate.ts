/**
 * Escalation Actions
 *
 * Orchestration logic for promoting inquiries to Research or Investigation focuses.
 * Creates a Focus via the backend API and links the inquiry.
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { workspaceStore } from '../stores/workspaces.svelte';
import { streamResearchQuerySSE, startInvestigation } from '../api';
import type { Inquiry } from '../types/inquiry';
import type { FocusType } from '../types/focus';
import type { ResearchResult } from '../types';

const API_BASE = '/api/v1';

export interface EscalationResult {
  focusId: string;
  workspaceId?: string;  // DEPRECATED: kept for backward compat
  type: FocusType;
}

/**
 * Derive a focus title from an inquiry's conversation.
 */
function deriveTitle(inquiry: Inquiry): string {
  const firstQuery = inquiry.messages.find(m => m.kind === 'query');
  if (firstQuery && firstQuery.kind === 'query') {
    const text = firstQuery.query;
    return text.length > 60 ? text.slice(0, 57) + '...' : text;
  }
  return inquiry.title || 'Untitled Research';
}

/**
 * Derive the focus statement from an inquiry's conversation.
 */
function deriveFocusStatement(inquiry: Inquiry): string {
  const queries = inquiry.messages
    .filter(m => m.kind === 'query')
    .map(m => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Create a Focus on the backend API.
 */
async function createFocusOnServer(
  type: FocusType,
  title: string,
  focusStatement: string,
): Promise<{ id: string }> {
  const res = await fetch(`${API_BASE}/focuses`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ type, title, focus_statement: focusStatement }),
  });
  if (!res.ok) {
    throw new Error(`Failed to create focus: ${res.status} ${res.statusText}`);
  }
  return res.json();
}

/**
 * Link an inquiry to a focus on the backend.
 */
async function linkInquiryOnServer(focusId: string, inquiryId: string): Promise<void> {
  const res = await fetch(`${API_BASE}/focuses/${focusId}/inquiries/${inquiryId}`, {
    method: 'POST',
  });
  if (!res.ok) {
    console.error(`Failed to link inquiry: ${res.status}`);
  }
}

/**
 * Escalate an inquiry to a Research focus.
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create focus on server
  const focus = await createFocusOnServer('research', title, focusStatement);

  // 2. Link inquiry to focus on server
  await linkInquiryOnServer(focus.id, inquiryId);

  // 3. Update local state
  inquiryStore.setFocusId(inquiryId, focus.id);

  // 4. Also create local workspace for backward compatibility (will be removed later)
  const workspaceId = workspaceStore.create(title, focusStatement, 'research', inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 5. Run initial research pipeline in background
  streamResearchQuerySSE(
    { query: focusStatement, mode: 'research' },
    {
      onStatus: (status) => console.log('[Research] Status:', status),
      onSources: (sources) => console.log('[Research] Sources:', sources.length),
      onAnswer: (answer) => console.log('[Research] Answer:', answer.slice(0, 100)),
      onDone: (result) => {
        console.log('[Research] Complete');
        if (result.claims && result.claims.length > 0) {
          workspaceStore.updateKnowledgeGraph(workspaceId, {
            claims: result.claims.map((c) => ({
              id: crypto.randomUUID(),
              text: c.text,
              status: c.status || 'unverified',
              confidence: c.confidence || 0.5,
              sources: c.sources || [],
              createdAt: Date.now(),
              updatedAt: Date.now(),
            })),
            evidence: [],
            sources: result.sources?.map((s) => ({
              id: crypto.randomUUID(),
              url: s.url,
              title: s.title,
              reliability: s.reliability || 0.5,
              createdAt: Date.now(),
            })) || [],
            connections: [],
          });
        }
      },
      onError: (error) => console.error('[Research] Error:', error),
    }
  );

  return { focusId: focus.id, workspaceId, type: 'research' };
}

/**
 * Escalate an inquiry to an Investigation focus.
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create focus on server
  const focus = await createFocusOnServer('investigation', title, focusStatement);

  // 2. Link inquiry to focus on server
  await linkInquiryOnServer(focus.id, inquiryId);

  // 3. Update local state
  inquiryStore.setFocusId(inquiryId, focus.id);

  // 4. Also create local workspace for backward compatibility
  const workspaceId = workspaceStore.create(title, focusStatement, 'investigation', inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 5. Start the Researcher Engine
  try {
    const result = await startInvestigation(focusStatement, 'investigation');
    console.log('[Investigation] Engine started:', result.investigationId);
    workspaceStore.setEngineStatus(workspaceId, 'active');
  } catch (e) {
    console.error('Failed to start researcher engine:', e);
    workspaceStore.setEngineStatus(workspaceId, 'paused');
  }

  return { focusId: focus.id, workspaceId, type: 'investigation' };
}

/**
 * Link an existing inquiry to an existing focus.
 */
export async function linkInquiryToFocus(inquiryId: string, focusId: string): Promise<void> {
  await linkInquiryOnServer(focusId, inquiryId);
  inquiryStore.setFocusId(inquiryId, focusId);
}

/**
 * Legacy: Link inquiry to workspace (kept for backward compat).
 */
export function linkInquiryToWorkspace(inquiryId: string, workspaceId: string): void {
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);
  workspaceStore.addInquiry(workspaceId, inquiryId);
}

/**
 * Unlink an inquiry from its focus.
 */
export async function unlinkInquiry(inquiryId: string): Promise<void> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) return;

  // Unlink from focus on server
  if (inquiry.focusId) {
    const res = await fetch(
      `${API_BASE}/focuses/${inquiry.focusId}/inquiries/${inquiryId}`,
      { method: 'DELETE' },
    );
    if (!res.ok) console.error('Failed to unlink from focus:', res.status);
    inquiryStore.setFocusId(inquiryId, null);
  }

  // Legacy workspace unlink
  if (inquiry.workspaceId) {
    workspaceStore.removeInquiry(inquiry.workspaceId, inquiryId);
    inquiryStore.setWorkspaceId(inquiryId, null);
  }
}

/**
 * Check if an inquiry is linked to a focus or workspace.
 */
export function isInquiryLinked(inquiryId: string): boolean {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  return !!(inquiry?.focusId || inquiry?.workspaceId);
}

/**
 * Get the linked workspace for an inquiry (legacy, kept for compat).
 */
export function getLinkedWorkspace(inquiryId: string) {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return undefined;
  return workspaceStore.get(inquiry.workspaceId);
}
