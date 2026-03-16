/**
 * Escalation Actions
 * 
 * Orchestration logic for promoting inquiries to Research or Investigation workspaces.
 * Coordinates between stores, API calls, and navigation.
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { workspaceStore } from '../stores/workspaces.svelte';
import { streamResearchQuerySSE, startInvestigation } from '../api';
import type { Inquiry } from '../types/inquiry';
import type { WorkspaceType } from '../types/workspace';
import type { ResearchResult } from '../types';

export interface EscalationResult {
  workspaceId: string;
  type: WorkspaceType;
}

/**
 * Derive a workspace title from an inquiry's conversation.
 * Uses the first user query as the title (truncated).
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
 * Derive the research focus from an inquiry's conversation.
 * Combines all user queries for a richer focus string.
 */
function deriveFocus(inquiry: Inquiry): string {
  const queries = inquiry.messages
    .filter(m => m.kind === 'query')
    .map(m => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Run the initial research pipeline for a Research workspace.
 * Uses the streamResearchQuerySSE to get research results.
 */
async function runInitialResearchPipeline(
  workspaceId: string,
  focus: string,
  onUpdate?: (result: ResearchResult) => void
): Promise<void> {
  return new Promise((resolve) => {
    const { abort, done } = streamResearchQuerySSE(
      {
        query: focus,
        mode: 'research',
      },
      {
        onStatus: (status) => {
          console.log('[Research] Status:', status);
        },
        onSources: (sources) => {
          console.log('[Research] Sources found:', sources.length);
        },
        onAnswer: (answer) => {
          console.log('[Research] Answer received:', answer.slice(0, 100) + '...');
        },
        onDone: (result) => {
          console.log('[Research] Research complete:', result);
          // Update workspace with research results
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
          onUpdate?.(result);
          resolve();
        },
        onError: (error) => {
          console.error('[Research] Error:', error);
          resolve(); // Don't fail the escalation on research errors
        },
      }
    );

    // Store abort function for cleanup if needed
    (window as unknown as { __researchAbort?: () => void }).__researchAbort = abort;
  });
}

/**
 * Escalate an inquiry to a Research workspace.
 * Returns the new workspace ID.
 * 
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focus = deriveFocus(inquiry);

  // 1. Create workspace using the local store (for immediate UI feedback)
  const workspaceId = workspaceStore.create(title, focus, 'research', inquiryId);

  // 2. Link inquiry to workspace (bidirectional)
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 3. Run initial research pipeline (async, non-blocking)
  // This runs in the background and updates the workspace when complete
  runInitialResearchPipeline(workspaceId, focus).catch((err) => {
    console.error('Failed to run initial research pipeline:', err);
  });

  return { workspaceId, type: 'research' };
}

/**
 * Escalate an inquiry to an Investigation workspace.
 * Returns the new workspace ID.
 * 
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focus = deriveFocus(inquiry);

  // 1. Create workspace (investigation type -- sets engineStatus to 'active')
  const workspaceId = workspaceStore.create(title, focus, 'investigation', inquiryId);

  // 2. Link inquiry to workspace (bidirectional)
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 3. Start the Researcher Engine on the backend
  try {
    const result = await startInvestigation(focus, 'investigation');
    console.log('[Investigation] Engine started:', result.investigationId);
    // Mark the engine as active in the workspace
    workspaceStore.setEngineStatus(workspaceId, 'active');
  } catch (e) {
    console.error('Failed to start researcher engine:', e);
    // Don't fail the escalation -- workspace was created, engine can be started later
    // Set status to paused so user can retry
    workspaceStore.setEngineStatus(workspaceId, 'paused');
  }

  return { workspaceId, type: 'investigation' };
}

/**
 * Link an existing inquiry to an existing workspace.
 * Creates a bidirectional link between the inquiry and workspace.
 * 
 * @param inquiryId - The ID of the inquiry to link
 * @param workspaceId - The ID of the target workspace
 */
export function linkInquiryToWorkspace(inquiryId: string, workspaceId: string): void {
  // Bidirectional link
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);
  workspaceStore.addInquiry(workspaceId, inquiryId);
}

/**
 * Unlink an inquiry from its workspace.
 * Removes the bidirectional link.
 * 
 * @param inquiryId - The ID of the inquiry to unlink
 */
export function unlinkInquiry(inquiryId: string): void {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return;

  workspaceStore.removeInquiry(inquiry.workspaceId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, null);
}

/**
 * Check if an inquiry is already linked to a workspace.
 * 
 * @param inquiryId - The ID of the inquiry to check
 * @returns True if the inquiry is linked to a workspace
 */
export function isInquiryLinked(inquiryId: string): boolean {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  return !!inquiry?.workspaceId;
}

/**
 * Get the linked workspace for an inquiry (if any).
 * 
 * @param inquiryId - The ID of the inquiry
 * @returns The linked workspace or undefined
 */
export function getLinkedWorkspace(inquiryId: string) {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return undefined;
  return workspaceStore.get(inquiry.workspaceId);
}
