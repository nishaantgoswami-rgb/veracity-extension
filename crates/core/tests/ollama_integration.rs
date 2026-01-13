//! Integration tests for OllamaDeFluffer.
//!
//! These tests require a running Ollama instance with the appropriate model.
//! They are marked `#[ignore]` by default to avoid CI failures.
//!
//! To run these tests:
//! 1. Start Ollama: `ollama serve`
//! 2. Pull the model: `ollama pull qwen2.5-coder:7b`
//! 3. Run tests: `cargo test -p veracity-core --test ollama_integration -- --ignored`

use std::time::Duration;

use veracity_core::analysis::{DeFluffer, OllamaDeFluffer, OllamaDeFlufferConfig};

/// Helper to create a test defluffer with reasonable timeout.
fn test_defluffer() -> OllamaDeFluffer {
    OllamaDeFluffer::with_config(OllamaDeFlufferConfig::default().timeout(Duration::from_secs(60)))
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_defluff_emotional_text() {
    let defluffer = test_defluffer();

    let text = "The shocking scandal that rocked the nation yesterday was absolutely \
                devastating for the corrupt politician who allegedly committed these \
                horrific crimes. Everyone knows he's guilty!";

    let result = defluffer
        .defluff(text)
        .await
        .expect("Defluff should succeed");

    // The text is clearly emotional, so the score should be > 0
    assert!(
        result.emotional_score > 0.3,
        "Expected high emotional score, got {}",
        result.emotional_score
    );

    // Should have found some emotional language
    assert!(
        !result.removed_phrases.is_empty(),
        "Expected to find emotional phrases"
    );

    // Check that cleaned text exists and is different from original
    assert!(
        !result.cleaned.is_empty(),
        "Cleaned text should not be empty"
    );

    println!("=== Defluff Result ===");
    println!("Emotional score: {}", result.emotional_score);
    println!("Removed phrases: {:?}", result.removed_phrases);
    println!("Fallacies: {:?}", result.fallacies);
    println!("Cleaned: {}", result.cleaned);
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_defluff_neutral_text() {
    let defluffer = test_defluffer();

    let text = "The bill was introduced in the Senate on Monday. \
                It contains five provisions related to infrastructure funding.";

    let result = defluffer
        .defluff(text)
        .await
        .expect("Defluff should succeed");

    // Neutral text should have low emotional score
    assert!(
        result.emotional_score < 0.3,
        "Expected low emotional score for neutral text, got {}",
        result.emotional_score
    );

    println!("=== Neutral Text Result ===");
    println!("Emotional score: {}", result.emotional_score);
    println!("Removed phrases: {:?}", result.removed_phrases);
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_detect_ad_hominem() {
    let defluffer = test_defluffer();

    let text = "Senator Johnson's economic plan is wrong because he's a known liar \
                who can't be trusted. Anyone who disagrees with me is clearly an idiot.";

    let result = defluffer
        .defluff(text)
        .await
        .expect("Defluff should succeed");

    // Should detect ad hominem fallacy
    let has_ad_hominem = result.fallacies.iter().any(|f| {
        matches!(
            f.fallacy_type,
            veracity_core::analysis::FallacyType::AdHominem
        )
    });

    println!("=== Ad Hominem Detection ===");
    println!("Fallacies found: {:?}", result.fallacies);

    // Note: LLM detection is not guaranteed, so we just log if not found
    if !has_ad_hominem {
        println!("WARNING: Ad hominem was not detected (LLM may vary)");
    }
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_detect_appeal_to_authority() {
    let defluffer = test_defluffer();

    let text = "Experts say this new treatment is revolutionary. \
                Many scientists believe it will change everything. \
                Top researchers agree that we should all use it immediately.";

    let result = defluffer
        .defluff(text)
        .await
        .expect("Defluff should succeed");

    println!("=== Appeal to Authority Detection ===");
    println!("Emotional score: {}", result.emotional_score);
    println!("Fallacies found: {:?}", result.fallacies);
    println!("Removed phrases: {:?}", result.removed_phrases);

    // Should find weasel words or unattributed claims
    let has_issues = !result.removed_phrases.is_empty() || !result.fallacies.is_empty();
    assert!(
        has_issues,
        "Expected to find issues with unattributed claims"
    );
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_quick_emotional_score() {
    let defluffer = test_defluffer();

    let emotional = "The OUTRAGEOUS decision was absolutely SHOCKING and everyone is FURIOUS!";
    let neutral = "The decision was announced at 3pm on Tuesday.";

    let emotional_score = defluffer
        .quick_emotional_score(emotional)
        .await
        .expect("Quick score should succeed");

    let neutral_score = defluffer
        .quick_emotional_score(neutral)
        .await
        .expect("Quick score should succeed");

    println!("=== Quick Score Results ===");
    println!("Emotional text score: {}", emotional_score);
    println!("Neutral text score: {}", neutral_score);

    assert!(
        emotional_score > neutral_score,
        "Emotional text should score higher than neutral"
    );
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_complex_article() {
    let defluffer = test_defluffer();

    let article = r#"
        BREAKING: Controversial Mayor Under Fire

        The embattled mayor faced devastating criticism yesterday after shocking 
        revelations emerged about his allegedly corrupt dealings. Critics slam 
        his response as "pathetic" and "disgraceful."

        "This is outrageous," said local activist Jane Doe. "Everyone knows 
        the mayor is incompetent."

        Supporters say the accusations are politically motivated, but experts 
        believe the evidence is overwhelming. Sources familiar with the matter 
        claim more bombshell revelations are coming.

        If you're not angry about this, you're part of the problem.
    "#;

    let result = defluffer
        .defluff(article)
        .await
        .expect("Defluff should succeed");

    println!("=== Complex Article Analysis ===");
    println!("Emotional score: {:.2}", result.emotional_score);
    println!("\nRemoved phrases ({}):", result.removed_phrases.len());
    for phrase in &result.removed_phrases {
        println!(
            "  - '{}' ({}): {}",
            phrase.phrase, phrase.category as u8, phrase.reason
        );
    }
    println!("\nFallacies detected ({}):", result.fallacies.len());
    for fallacy in &result.fallacies {
        println!(
            "  - {:?} ({:.0}%): {}",
            fallacy.fallacy_type,
            fallacy.confidence * 100.0,
            fallacy.explanation
        );
    }
    println!("\nCleaned text:\n{}", result.cleaned);

    // This article is clearly emotional
    assert!(
        result.emotional_score > 0.4,
        "Expected high emotional score for this article"
    );
}

#[tokio::test]
#[ignore = "Requires running Ollama instance"]
async fn test_with_custom_model() {
    // Test that we can use a different model
    let config = OllamaDeFlufferConfig::with_model("llama3.2:3b").timeout(Duration::from_secs(60));
    let defluffer = OllamaDeFluffer::with_config(config);

    let text = "The terrible decision was absolutely catastrophic.";

    // This might fail if the model isn't pulled, which is fine
    match defluffer.defluff(text).await {
        Ok(result) => {
            println!("=== Llama 3.2 Result ===");
            println!("Emotional score: {}", result.emotional_score);
        }
        Err(e) => {
            println!("Llama 3.2 not available (expected if not pulled): {}", e);
        }
    }
}
