/**
 * Escalation Actions
 * 
 * Orchestration logic for promoting inquiries to Research or Investigation workspaces.
 * Coordinates between stores, API calls, and navigation.
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { workspaceStore } from '../stores/workspaces.svelte';
import type { Inquiry } from '../types/inquiry';
import type { WorkspaceType } from '../types/workspace';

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

  // 3. TODO: Run initial research pipeline (async, non-blocking)
  // The caller should set up stream callbacks to update the workspace
  // This function returns the workspace ID for navigation
  // 
  // Example usage:
  // const { abort, done } = streamResearch(
  //   focus,
  //   workspaceId,
  //   workspace.knowledgeGraph.claims,
  //   {
  //     onComplete: (data) => {
  //       workspaceStore.updateKnowledgeGraph(workspaceId, data);
  //     },
  //   },
  // );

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

  // 3. TODO: Start the Researcher Engine on the backend
  // This should be called via API. For now, we just create the workspace.
  // 
  // Example usage:
  // try {
  //   await startEngine(workspaceId);
  // } catch (e) {
  //   console.error('Failed to start researcher engine:', e);
  //   // Don't fail the escalation -- workspace was created
  // }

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
