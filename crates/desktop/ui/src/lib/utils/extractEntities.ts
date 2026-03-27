import type { KgNodeType, ConfidenceLevel } from '../types/focus';

/**
 * A proposed entity extracted from inquiry results.
 * The user reviews these before they become KG nodes.
 */
export interface ProposedEntity {
  tempId: string;               // temporary client-side ID
  label: string;
  displayName: string;
  nodeType: KgNodeType;
  confidenceScore: number;
  confidenceLevel: ConfidenceLevel;
  sourceText: string;           // original text this was extracted from
  selected: boolean;            // whether user has checked it for inclusion
}

/**
 * A proposed relationship between two proposed entities.
 */
export interface ProposedRelationship {
  fromTempId: string;
  toTempId: string;
  relationshipType: string;
  confidenceScore: number;
}

function scoreToLevel(score: number): ConfidenceLevel {
  if (score >= 0.85) return 'very_high';
  if (score >= 0.65) return 'high';
  if (score >= 0.4) return 'medium';
  return 'low';
}

/**
 * Extract proposed entities from an inquiry result.
 *
 * For now this is simple extraction:
 * - Each claim → "claim" node
 * - Each source → "source" node
 * - Claim-source relationships → edges
 *
 * In the future this will use NLP/LLM entity extraction.
 */
export function extractEntitiesFromResult(result: {
  claims?: Array<{ text: string; status?: string; confidence?: number; sources?: string[] }>;
  sources?: Array<{ url: string; title: string; reliability?: number }>;
}): { entities: ProposedEntity[]; relationships: ProposedRelationship[] } {
  const entities: ProposedEntity[] = [];
  const relationships: ProposedRelationship[] = [];

  const claimMap = new Map<number, string>(); // index → tempId
  const sourceMap = new Map<string, string>(); // url → tempId

  // Extract claims
  if (result.claims) {
    result.claims.forEach((claim, i) => {
      const tempId = `prop_claim_${i}_${Date.now()}`;
      claimMap.set(i, tempId);
      const score = claim.confidence ?? 0.5;
      entities.push({
        tempId,
        label: claim.text.slice(0, 100),
        displayName: claim.text.length > 60 ? claim.text.slice(0, 57) + '...' : claim.text,
        nodeType: 'claim',
        confidenceScore: score,
        confidenceLevel: scoreToLevel(score),
        sourceText: claim.text,
        selected: true, // default checked
      });
    });
  }

  // Extract sources
  if (result.sources) {
    result.sources.forEach((source, i) => {
      const tempId = `prop_source_${i}_${Date.now()}`;
      sourceMap.set(source.url, tempId);
      const score = source.reliability ?? 0.5;
      entities.push({
        tempId,
        label: source.title || source.url,
        displayName: source.title || source.url,
        nodeType: 'source',
        confidenceScore: score,
        confidenceLevel: scoreToLevel(score),
        sourceText: source.url,
        selected: true,
      });
    });
  }

  // Create claim → source relationships
  if (result.claims) {
    result.claims.forEach((claim, i) => {
      const claimTempId = claimMap.get(i);
      if (!claimTempId) return;
      if (claim.sources) {
        for (const sourceUrl of claim.sources) {
          const sourceTempId = sourceMap.get(sourceUrl);
          if (sourceTempId) {
            relationships.push({
              fromTempId: claimTempId,
              toTempId: sourceTempId,
              relationshipType: 'sourced_from',
              confidenceScore: claim.confidence ?? 0.5,
            });
          }
        }
      }
    });
  }

  return { entities, relationships };
}

/**
 * Extract proposed entities from a chat response (quick_check inquiry).
 *
 * Chat responses have markdown text + a sources array (url, title, snippet).
 * We extract:
 * - Each source → "source" node
 * - Key findings from the text → "claim" nodes (split by bullet points or paragraphs)
 */
export function extractEntitiesFromChat(
  text: string,
  sources: Array<{ url: string; title: string; snippet?: string }>
): { entities: ProposedEntity[]; relationships: ProposedRelationship[] } {
  const entities: ProposedEntity[] = [];
  const relationships: ProposedRelationship[] = [];
  const sourceMap = new Map<number, string>(); // 1-based index → tempId

  // Extract sources
  sources.forEach((source, i) => {
    const tempId = `prop_source_${i}_${Date.now()}`;
    sourceMap.set(i + 1, tempId);
    entities.push({
      tempId,
      label: source.title || source.url,
      displayName: source.title || source.url,
      nodeType: 'source',
      confidenceScore: 0.5,
      confidenceLevel: 'medium',
      sourceText: source.url,
      selected: true,
    });
  });

  // Extract findings from markdown — look for bullet points with substance
  const lines = text.split('\n');
  let claimIdx = 0;
  for (const line of lines) {
    const trimmed = line.trim();
    // Skip section headers, empty lines, short lines
    if (!trimmed || trimmed.startsWith('#') || trimmed.length < 30) continue;
    // Match bullet points or numbered items with actual content
    const bulletMatch = trimmed.match(/^[-*•]\s+(.+)/) || trimmed.match(/^\d+\.\s+(.+)/);
    if (bulletMatch) {
      const content = bulletMatch[1];
      // Skip meta-content (evidence strength notes, etc.)
      if (content.match(/^(confirmed by|single source|citation chain|evidence is thin)/i)) continue;

      const tempId = `prop_claim_${claimIdx}_${Date.now()}`;
      // Find cited source numbers [N]
      const citations = [...content.matchAll(/\[(\d+)\]/g)].map(m => parseInt(m[1], 10));

      entities.push({
        tempId,
        label: content.replace(/\[\d+\]/g, '').trim().slice(0, 100),
        displayName: content.replace(/\[\d+\]/g, '').trim().slice(0, 60),
        nodeType: 'claim',
        confidenceScore: citations.length > 1 ? 0.7 : 0.5,
        confidenceLevel: citations.length > 1 ? 'high' : 'medium',
        sourceText: content,
        selected: true,
      });

      // Link claim to cited sources
      for (const citNum of citations) {
        const sourceTempId = sourceMap.get(citNum);
        if (sourceTempId) {
          relationships.push({
            fromTempId: tempId,
            toTempId: sourceTempId,
            relationshipType: 'sourced_from',
            confidenceScore: 0.6,
          });
        }
      }
      claimIdx++;
    }
  }

  return { entities, relationships };
}
