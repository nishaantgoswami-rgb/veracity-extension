/**
 * Veracity API - Cloudflare Worker
 * News article credibility analysis using Groq LLM
 */

// CORS headers for extension requests
const CORS_HEADERS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

// Source reliability scores (curated database)
const SOURCE_SCORES = {
  // High reliability (70+)
  'thehindu.com': 78,
  'indianexpress.com': 75,
  'scroll.in': 76,
  'thewire.in': 74,
  'newslaundry.com': 80,
  'deccanherald.com': 72,
  'theprint.in': 70,
  'livemint.com': 73,
  
  // Medium reliability (50-69)
  'ndtv.com': 68,
  'hindustantimes.com': 65,
  'timesofindia.indiatimes.com': 60,
  'firstpost.com': 62,
  'news18.com': 58,
  'thequint.com': 67,
  'moneycontrol.com': 65,
  
  // Lower reliability (below 50)
  'republicworld.com': 35,
  'zeenews.india.com': 40,
  'timesnownews.com': 42,
  'opindia.com': 25,
  'swarajyamag.com': 38,
};

/**
 * Main request handler
 */
export default {
  async fetch(request, env, ctx) {
    // Handle CORS preflight
    if (request.method === 'OPTIONS') {
      return new Response(null, { headers: CORS_HEADERS });
    }

    const url = new URL(request.url);
    
    try {
      // Route requests
      if (url.pathname === '/v1/analyze' && request.method === 'POST') {
        return await handleAnalyze(request, env, ctx);
      }
      
      if (url.pathname === '/v1/source-score' && request.method === 'GET') {
        return await handleSourceScore(request, env);
      }
      
      if (url.pathname === '/health') {
        return jsonResponse({ status: 'ok', version: '0.1.0' });
      }
      
      return jsonResponse({ error: 'Not found' }, 404);
    } catch (error) {
      console.error('Request error:', error);
      return jsonResponse({ error: 'Internal server error' }, 500);
    }
  },
};

/**
 * Handle article analysis request
 */
async function handleAnalyze(request, env, ctx) {
  const body = await request.json();
  const { url, headline, text, hostname } = body;
  
  if (!url || !text) {
    return jsonResponse({ error: 'Missing required fields: url, text' }, 400);
  }

  // Check cache first
  const cacheKey = `analysis:${hashString(url)}`;
  if (env.CACHE) {
    const cached = await env.CACHE.get(cacheKey, 'json');
    if (cached) {
      return jsonResponse({ ...cached, cached: true });
    }
  }

  // Get source reliability score
  const sourceScore = getSourceScore(hostname);
  
  // Analyze with Groq LLM
  let llmAnalysis;
  try {
    llmAnalysis = await analyzeWithGroq(env.GROQ_API_KEY, {
      headline,
      text: text.slice(0, 8000), // Limit text length
      hostname,
    });
  } catch (error) {
    console.error('Groq analysis failed:', error);
    // Fallback to basic analysis if LLM fails
    llmAnalysis = {
      claimsCount: estimateClaimCount(text),
      emotionalLevel: 'Unknown',
      warnings: [],
      summary: 'LLM analysis unavailable',
    };
  }

  // Calculate overall score
  const score = calculateOverallScore(sourceScore, llmAnalysis);

  const result = {
    score,
    sourceScore,
    claimsCount: llmAnalysis.claimsCount,
    emotionalLevel: llmAnalysis.emotionalLevel,
    warnings: llmAnalysis.warnings,
    claims: llmAnalysis.claims || [],
    summary: llmAnalysis.summary,
    analyzedAt: new Date().toISOString(),
  };

  // Cache result for 1 hour
  if (env.CACHE) {
    ctx.waitUntil(
      env.CACHE.put(cacheKey, JSON.stringify(result), { expirationTtl: 3600 })
    );
  }

  return jsonResponse(result);
}

/**
 * Handle source score lookup
 */
async function handleSourceScore(request, env) {
  const url = new URL(request.url);
  const hostname = url.searchParams.get('hostname');
  
  if (!hostname) {
    return jsonResponse({ error: 'Missing hostname parameter' }, 400);
  }
  
  const score = getSourceScore(hostname);
  return jsonResponse({ hostname, score });
}

/**
 * Analyze article with Groq LLM
 */
async function analyzeWithGroq(apiKey, { headline, text, hostname }) {
  const prompt = `You are a news credibility analyst. Analyze this article for factual accuracy, bias, and credibility.

HEADLINE: ${headline}

ARTICLE TEXT (truncated):
${text}

SOURCE: ${hostname}

Analyze and respond in JSON format ONLY (no markdown, no explanation):
{
  "claimsCount": <number of factual claims made>,
  "claims": [<list of up to 5 key claims as strings>],
  "emotionalLevel": "<Low|Medium|High>",
  "biasDirection": "<Left|Center-Left|Center|Center-Right|Right|Unknown>",
  "warnings": [<list of credibility concerns as strings, max 3>],
  "summary": "<one sentence summary of credibility assessment>"
}

Focus on:
- Counting verifiable factual claims
- Detecting emotional or sensationalist language
- Identifying unsourced claims
- Noting any logical fallacies
- Assessing balance and fairness`;

  const response = await fetch('https://api.groq.com/openai/v1/chat/completions', {
    method: 'POST',
    headers: {
      'Authorization': `Bearer ${apiKey}`,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      model: 'llama-3.3-70b-versatile',
      messages: [
        {
          role: 'system',
          content: 'You are a factual news analysis AI. Always respond with valid JSON only, no markdown formatting.',
        },
        {
          role: 'user',
          content: prompt,
        },
      ],
      temperature: 0.3,
      max_tokens: 1000,
    }),
  });

  if (!response.ok) {
    const error = await response.text();
    throw new Error(`Groq API error: ${response.status} - ${error}`);
  }

  const data = await response.json();
  const content = data.choices[0]?.message?.content;
  
  if (!content) {
    throw new Error('Empty response from Groq');
  }

  // Parse JSON response (handle potential markdown code blocks)
  let parsed;
  try {
    // Remove markdown code blocks if present
    const cleaned = content.replace(/```json\n?/g, '').replace(/```\n?/g, '').trim();
    parsed = JSON.parse(cleaned);
  } catch (e) {
    console.error('Failed to parse Groq response:', content);
    throw new Error('Invalid JSON from Groq');
  }

  return {
    claimsCount: parsed.claimsCount || 0,
    claims: parsed.claims || [],
    emotionalLevel: parsed.emotionalLevel || 'Unknown',
    biasDirection: parsed.biasDirection || 'Unknown',
    warnings: parsed.warnings || [],
    summary: parsed.summary || '',
  };
}

/**
 * Get source reliability score
 */
function getSourceScore(hostname) {
  if (!hostname) return 50;
  
  // Normalize hostname
  const normalized = hostname.toLowerCase().replace(/^www\./, '');
  
  // Check exact match
  if (SOURCE_SCORES[normalized]) {
    return SOURCE_SCORES[normalized];
  }
  
  // Check partial match (for subdomains)
  for (const [domain, score] of Object.entries(SOURCE_SCORES)) {
    if (normalized.endsWith(domain)) {
      return score;
    }
  }
  
  // Unknown source - default to neutral
  return 50;
}

/**
 * Calculate overall credibility score
 */
function calculateOverallScore(sourceScore, llmAnalysis) {
  // Weights: source reputation 40%, content analysis 60%
  let contentScore = 70; // Default

  // Adjust based on emotional level
  if (llmAnalysis.emotionalLevel === 'High') {
    contentScore -= 20;
  } else if (llmAnalysis.emotionalLevel === 'Medium') {
    contentScore -= 10;
  }

  // Adjust based on warnings
  contentScore -= (llmAnalysis.warnings?.length || 0) * 5;

  // Ensure bounds
  contentScore = Math.max(20, Math.min(100, contentScore));

  // Weighted average
  const overall = Math.round(sourceScore * 0.4 + contentScore * 0.6);
  return Math.max(10, Math.min(100, overall));
}

/**
 * Estimate claim count (fallback when LLM unavailable)
 */
function estimateClaimCount(text) {
  // Simple heuristic: count sentences with numbers or quotes
  const sentences = text.split(/[.!?]+/);
  let claims = 0;
  
  for (const sentence of sentences) {
    if (/\d+/.test(sentence) || /"[^"]+"/.test(sentence) || /said|stated|reported|according/i.test(sentence)) {
      claims++;
    }
  }
  
  return Math.min(claims, 20);
}

/**
 * Simple string hash for cache keys
 */
function hashString(str) {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    const char = str.charCodeAt(i);
    hash = ((hash << 5) - hash) + char;
    hash = hash & hash;
  }
  return Math.abs(hash).toString(16);
}

/**
 * JSON response helper
 */
function jsonResponse(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      'Content-Type': 'application/json',
      ...CORS_HEADERS,
    },
  });
}
