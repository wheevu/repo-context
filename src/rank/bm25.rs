//! Lightweight BM25 scoring for task-driven chunk reranking.
//!
//! These functions are public API for downstream users. Internal usage
//! may be added in the future.

use crate::domain::Chunk;
use std::collections::{HashMap, HashSet};

const K1: f64 = 1.5;
const B: f64 = 0.75;

/// Scores chunks against a query using BM25 algorithm.
///
/// BM25 is a probabilistic retrieval function that ranks chunks based on
/// query term frequency and document length normalization.
///
/// # Arguments
/// * `chunks` - Chunks to score
/// * `query` - Query string
///
/// # Returns
/// Vector of scores (higher = more relevant)
pub fn score_query_against_chunks(chunks: &[Chunk], query: &str) -> Vec<f64> {
    if chunks.is_empty() {
        return Vec::new();
    }

    let query_terms = tokenize(query);
    if query_terms.is_empty() {
        return vec![0.0; chunks.len()];
    }

    let query_set: HashSet<&str> = query_terms.iter().map(String::as_str).collect();
    let mut docs: Vec<(usize, HashMap<String, usize>)> = Vec::with_capacity(chunks.len());
    let mut doc_freq: HashMap<String, usize> = HashMap::new();
    let mut total_len = 0usize;

    for chunk in chunks {
        let tokens = tokenize(&chunk.content);
        let len = tokens.len();
        total_len += len;
        let mut term_freq = HashMap::new();
        for term in tokens {
            if query_set.contains(term.as_str()) {
                *term_freq.entry(term).or_insert(0) += 1;
            }
        }
        for term in term_freq.keys() {
            *doc_freq.entry(term.clone()).or_insert(0) += 1;
        }
        docs.push((len, term_freq));
    }

    let avg_doc_len = (total_len as f64 / chunks.len() as f64).max(1.0);
    let total_docs = chunks.len() as f64;

    docs.into_iter()
        .map(|(len, term_freq)| {
            if len == 0 {
                return 0.0;
            }

            let dl = len as f64;
            query_terms.iter().fold(0.0, |acc, term| {
                let tf = *term_freq.get(term.as_str()).unwrap_or(&0) as f64;
                if tf <= 0.0 {
                    return acc;
                }

                let df = *doc_freq.get(term).unwrap_or(&0) as f64;
                let idf = ((total_docs - df + 0.5) / (df + 0.5) + 1.0).ln();
                let denom = tf + K1 * (1.0 - B + B * (dl / avg_doc_len));
                let score = idf * ((tf * (K1 + 1.0)) / denom);
                acc + score
            })
        })
        .collect()
}

/// Tokenizes text for deterministic local retrieval.
pub fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut previous_was_lowercase = false;

    let flush = |current: &mut String, tokens: &mut Vec<String>| {
        if current.chars().count() >= 2 {
            tokens.push(current.clone());
        }
        current.clear();
    };

    for ch in text.chars() {
        if !ch.is_alphanumeric() {
            flush(&mut current, &mut tokens);
            previous_was_lowercase = false;
            continue;
        }

        if ch.is_uppercase() && previous_was_lowercase {
            flush(&mut current, &mut tokens);
        }
        for lower in ch.to_lowercase() {
            current.push(lower);
        }
        previous_was_lowercase = ch.is_lowercase() || ch.is_numeric();
    }
    flush(&mut current, &mut tokens);
    tokens
}

#[cfg(test)]
mod tests {
    use super::{score_query_against_chunks, tokenize};
    use crate::domain::Chunk;
    use std::collections::BTreeSet;

    #[test]
    fn bm25_scores_relevant_chunk_higher() {
        let chunks = vec![
            Chunk {
                id: "1".to_string(),
                path: "src/auth.rs".to_string(),
                language: "rust".to_string(),
                start_line: 1,
                end_line: 10,
                content: "fn refresh_token() { oauth refresh token logic }".to_string(),
                priority: 0.5,
                tags: BTreeSet::new(),
                token_estimate: 20,
                file_id: String::new(),
                chunk_index: 0,
                chunks_in_file: 0,
                byte_start: None,
                byte_end: None,
                content_sha256: String::new(),
                file_sha256: String::new(),
            },
            Chunk {
                id: "2".to_string(),
                path: "src/math.rs".to_string(),
                language: "rust".to_string(),
                start_line: 1,
                end_line: 10,
                content: "fn add(a: i32, b: i32) -> i32 { a + b }".to_string(),
                priority: 0.5,
                tags: BTreeSet::new(),
                token_estimate: 20,
                file_id: String::new(),
                chunk_index: 0,
                chunks_in_file: 0,
                byte_start: None,
                byte_end: None,
                content_sha256: String::new(),
                file_sha256: String::new(),
            },
        ];

        let scores = score_query_against_chunks(&chunks, "oauth token refresh");
        assert_eq!(scores.len(), 2);
        assert!(scores[0] > scores[1]);
    }

    #[test]
    fn tokenizer_splits_paths_snake_case_kebab_case_and_camel_case() {
        assert_eq!(
            tokenize("OAuthRefresh/foo_bar-v2.rs"),
            ["oauth", "refresh", "foo", "bar", "v2", "rs"]
        );
    }
}
