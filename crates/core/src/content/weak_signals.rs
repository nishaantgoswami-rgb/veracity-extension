//! Heuristic detection of weak sourcing indicators.
//!
//! Detects phrases indicating:
//! - Anonymous or unnamed sources
//! - Hearsay and unverified claims
//! - Loaded language and weasel words
//! - Unattributed assertions

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeakSignal {
    pub phrase: String,
    pub signal_type: WeakSignalType,
    pub context: String,
    pub position: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeakSignalType {
    AnonymousSource,
    HearsayPhrase,
    WeaselWord,
    LoadedAdjective,
    UnattributedClaim,
    VagueAttribution,
    Speculation,
    UnverifiedAssertion,
}

impl WeakSignalType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AnonymousSource => "anonymous_source",
            Self::HearsayPhrase => "hearsay_phrase",
            Self::WeaselWord => "weasel_word",
            Self::LoadedAdjective => "loaded_adjective",
            Self::UnattributedClaim => "unattributed_claim",
            Self::VagueAttribution => "vague_attribution",
            Self::Speculation => "speculation",
            Self::UnverifiedAssertion => "unverified_assertion",
        }
    }
}

pub struct WeakSignalDetector;

impl WeakSignalDetector {
    const ANONYMOUS_SOURCE_PATTERNS: &'static [&'static str] = &[
        "anonymous source",
        "unnamed source",
        "sources familiar with",
        "sources say",
        "sources told",
        "sources spoke",
        "sources requested",
        "sources granted",
        "anonymous officials",
        "anonymous administration",
        "anonymous democratic",
        "anonymous republican",
        "people familiar with",
        "people with knowledge",
        "person familiar with",
        "officials familiar",
        "officials say",
        "officials spoke",
        "administration officials",
        "according to sources",
        "lawmakers say",
    ];

    const HEARSAY_PATTERNS: &'static [&'static str] = &[
        "reportedly",
        "allegedly",
        "supposedly",
        "apparently",
        "reportedly",
        "it is believed",
        "it is thought",
        "it is considered",
        "it appears",
        "it seems",
        "sources indicate",
        "reports suggest",
        "reports indicate",
        "evidence suggests",
        "evidence indicates",
        "concerns that",
        "fears that",
        "warnings that",
    ];

    const WEASEL_WORD_PATTERNS: &'static [&'static str] = &[
        "some say",
        "many say",
        "many believe",
        "some believe",
        "critics say",
        "experts say",
        "analysts say",
        "observers say",
        "commentators say",
        "pundits say",
        "some observers",
        "critics argue",
        "proponents argue",
        "advocates say",
        "supporters say",
        "opponents say",
    ];

    const VAGUE_ATTRIBUTION_PATTERNS: &'static [&'static str] = &[
        "widely seen",
        "commonly believed",
        "generally accepted",
        "widely regarded",
        "commonly understood",
        "widely recognized",
        "generally believed",
        "widely reported",
        "rumored to",
        "speculated to",
    ];

    const LOADED_ADJECTIVES: &'static [&'static str] = &[
        "shocking",
        "explosive",
        "devastating",
        "scandalous",
        "controversial",
        "outrageous",
        "horrific",
        "appalling",
        "disturbing",
        "alarming",
        "astounding",
        "stunning",
        "bombshell",
        "slammed",
        "ripped",
        "destroyed",
        "obliterated",
        "decimated",
    ];

    const SPECULATION_PATTERNS: &'static [&'static str] = &[
        "could be",
        "may be",
        "might be",
        "might have",
        "could have",
        "may have",
        "would be",
        "expected to be",
        "likely to",
        "potentially",
        "in the works",
        "under consideration",
        "being discussed",
        "being weighed",
        "up in the air",
    ];

    pub fn detect(text: &str) -> Vec<WeakSignal> {
        let mut signals = Vec::new();
        let sentence_delimiters = ['.', '!', '?'];
        let sentences: Vec<_> = text.split(|c| sentence_delimiters.contains(&c)).collect();

        for sentence in sentences {
            let sentence_lower = sentence.to_lowercase();
            let position = text.find(sentence).unwrap_or(0);

            for pattern in Self::ANONYMOUS_SOURCE_PATTERNS {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::AnonymousSource,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }

            for pattern in Self::HEARSAY_PATTERNS {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::HearsayPhrase,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }

            for pattern in Self::WEASEL_WORD_PATTERNS {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::WeaselWord,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }

            for pattern in Self::VAGUE_ATTRIBUTION_PATTERNS {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::VagueAttribution,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }

            for pattern in Self::LOADED_ADJECTIVES {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::LoadedAdjective,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }

            for pattern in Self::SPECULATION_PATTERNS {
                if sentence_lower.contains(&pattern.to_lowercase()) {
                    signals.push(WeakSignal {
                        phrase: pattern.to_string(),
                        signal_type: WeakSignalType::Speculation,
                        context: sentence.trim().to_string(),
                        position,
                    });
                }
            }
        }

        signals
    }

    pub fn signal_severity(signal: &WeakSignal) -> f32 {
        match signal.signal_type {
            WeakSignalType::AnonymousSource => 0.9,
            WeakSignalType::HearsayPhrase => 0.7,
            WeakSignalType::UnattributedClaim => 0.8,
            WeakSignalType::VagueAttribution => 0.6,
            WeakSignalType::WeaselWord => 0.4,
            WeakSignalType::LoadedAdjective => 0.3,
            WeakSignalType::Speculation => 0.5,
            WeakSignalType::UnverifiedAssertion => 0.7,
        }
    }

    pub fn overall_weakness_score(signals: &[WeakSignal]) -> f32 {
        if signals.is_empty() {
            return 0.0;
        }

        let total_severity: f32 = signals.iter().map(Self::signal_severity).sum();
        let count = signals.len() as f32;

        let avg_severity = total_severity / count;
        let density_penalty = count.min(1.0) * 0.2;

        (avg_severity - density_penalty).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_anonymous_source() {
        let text = "According to anonymous sources, the company is planning to lay off workers.";
        let signals = WeakSignalDetector::detect(text);

        let has_anonymous = signals
            .iter()
            .any(|s| s.signal_type == WeakSignalType::AnonymousSource);
        assert!(has_anonymous);
    }

    #[test]
    fn test_detect_hearsay() {
        let text = "The president reportedly approved the plan yesterday.";
        let signals = WeakSignalDetector::detect(text);

        assert!(signals
            .iter()
            .any(|s| s.signal_type == WeakSignalType::HearsayPhrase));
    }

    #[test]
    fn test_detect_weasel_words() {
        let text = "Some say the economy is improving, but critics say otherwise.";
        let signals = WeakSignalDetector::detect(text);

        assert!(signals
            .iter()
            .any(|s| s.signal_type == WeakSignalType::WeaselWord));
    }

    #[test]
    fn test_weakness_score() {
        let signals = vec![
            WeakSignal {
                phrase: "anonymous source".to_string(),
                signal_type: WeakSignalType::AnonymousSource,
                context: "test".to_string(),
                position: 0,
            },
            WeakSignal {
                phrase: "reportedly".to_string(),
                signal_type: WeakSignalType::HearsayPhrase,
                context: "test".to_string(),
                position: 0,
            },
        ];

        let score = WeakSignalDetector::overall_weakness_score(&signals);
        assert!(score > 0.0);
    }
}
