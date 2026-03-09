//! Provenance tracing service operations.

use url::Url;
use veracity_core::provenance::PrimarySourceHunter;

use crate::error::{ServiceError, ServiceResult};
use crate::types::EvidenceChainInfo;

/// Trace the provenance of an article by following its links to find primary sources.
pub async fn trace_provenance(
    article_url: &str,
    article_title: &str,
    links: &[String],
    claim: Option<&str>,
) -> ServiceResult<EvidenceChainInfo> {
    let parsed_url = Url::parse(article_url)
        .map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", article_url, e)))?;

    let parsed_links: Vec<Url> = links.iter().filter_map(|l| Url::parse(l).ok()).collect();

    tracing::info!(url = %article_url, link_count = parsed_links.len(), "Tracing provenance");

    let hunter = PrimarySourceHunter::new();
    let claim_text = claim.unwrap_or(article_title);

    let chain = hunter
        .build_chain(&parsed_url, article_title, &parsed_links, claim_text)
        .await
        .map_err(|e| ServiceError::Internal(format!("Provenance tracing failed: {}", e)))?;

    tracing::info!(
        nodes = chain.nodes.len(),
        has_primary = chain.has_primary_source,
        score = chain.credibility_score,
        "Provenance trace complete"
    );

    Ok(EvidenceChainInfo::from(chain))
}

/// Get a quick provenance score without full chain building.
pub async fn quick_provenance_score(article_url: &str, links: &[String]) -> ServiceResult<u8> {
    let parsed_url = Url::parse(article_url)
        .map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", article_url, e)))?;

    let parsed_links: Vec<Url> = links.iter().filter_map(|l| Url::parse(l).ok()).collect();

    let hunter = PrimarySourceHunter::new();
    let chain = hunter
        .build_chain(&parsed_url, "Quick check", &parsed_links, "")
        .await
        .map_err(|e| ServiceError::Internal(format!("Quick provenance failed: {}", e)))?;

    Ok(chain.credibility_score)
}
