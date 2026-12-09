use core::cmp;
use deunicode::deunicode;
use itertools::Itertools;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use std::collections::HashMap;

#[derive(PartialEq, Clone)]
pub struct WordleEntity {
    pub word: String,
    pub frequency: f32,
    pub entropy: f64,
    pub is_candidate: bool,
}

#[derive(PartialEq, Clone, Debug, Hash, Eq)]
pub enum Pattern {
    Incorrect,
    Misplaced,
    Correct,
}

fn usize_to_f64(value: usize) -> f64 {
    f64::from(u32::try_from(value).expect("word counts should fit into u32"))
}

pub fn get_uniform_entropy(count: usize) -> f64 {
    if count == 0 {
        0.0
    } else {
        usize_to_f64(count).log2()
    }
}

fn get_entropy(probabilities: &[f64]) -> f64 {
    probabilities
        .iter()
        .map(|probability| -probability * probability.log2())
        .sum()
}

//thanks https://github.com/conradludgate/wordle/blob/main/src/lib.rs
fn get_pattern(actual_word: &str, target_word: &str) -> Vec<Pattern> {
    let mut pattern_list = vec![Pattern::Incorrect; actual_word.len()];

    let actual_word = actual_word.as_bytes();
    let mut target_word = target_word.as_bytes().to_owned();

    // find exact matches first
    for (i, &b) in actual_word.iter().enumerate() {
        if target_word[i] == b {
            target_word[i] = 0; // letters only match once
            pattern_list[i] = Pattern::Correct;
        }
    }

    // now, find amber matches
    for (i, &b) in actual_word.iter().enumerate() {
        if pattern_list[i] != Pattern::Incorrect {
            continue;
        }
        if let Some(j) = target_word.iter().position(|&x| x == b) {
            target_word[j] = 0; // letters only match once
            pattern_list[i] = Pattern::Misplaced;
        }
    }

    pattern_list
}

fn parse_line(line: &str, word_length: usize, first_char: &str) -> Option<(String, f32)> {
    let (word, freq) = line.split_once(';')?;
    let decoded_word = deunicode(word);
    let parsed_freq = freq.parse::<f32>().ok()?;

    if word.chars().all(char::is_alphabetic)
        && word.chars().count() == word_length
        && (first_char.chars().count() == 0 || decoded_word.starts_with(first_char.chars().next()?))
    {
        return Some((decoded_word, parsed_freq));
    }
    None
}

pub fn retrieve_recommended_words(
    patterns: &[(String, String)],
    word_length: usize,
    first_char: &str,
) -> Vec<WordleEntity> {
    fn entropy_by_word(actual_word: &str, possible_words: &[String]) -> f64 {
        if possible_words.is_empty() {
            return 0.0;
        }

        let patterns = possible_words
            .iter()
            .map(|word| get_pattern(actual_word, word))
            .collect_vec();
        let total_pattern_count = usize_to_f64(patterns.len());
        let probabilities = patterns
            .iter()
            .map(|t| (t, t))
            .into_group_map()
            .values()
            .map(|group| usize_to_f64(group.len()) / total_pattern_count)
            .collect_vec();
        get_entropy(&probabilities)
    }

    let word_dictionary = include_str!("Lexique381.csv")
        .lines()
        .filter_map(|line| parse_line(line, word_length, first_char))
        .into_group_map_by(|(word, _)| word.clone())
        .iter()
        .map(|(key, group)| (key.clone(), group.iter().map(|(_, freq)| freq).sum()))
        .collect_vec();

    let rules = patterns
        .iter()
        .map(|(word, pattern)| {
            Rule::new(
                word,
                &pattern
                    .chars()
                    .map(|c| match c {
                        '0' => Pattern::Incorrect,
                        '1' => Pattern::Misplaced,
                        '2' => Pattern::Correct,
                        _ => todo!(),
                    })
                    .collect_vec(),
            )
        })
        .collect_vec();

    let possible_words = word_dictionary
        .iter()
        .filter(|(word, _)| rules.iter().all(|rule| rule.Is_Word_Conform(word)))
        .map(|(word, _)| word)
        .cloned()
        .collect_vec();

    #[cfg(target_arch = "wasm32")]
    let entities: Vec<WordleEntity> = word_dictionary
        .iter()
        .map(|(word, freq)| WordleEntity {
            entropy: entropy_by_word(word, &possible_words),
            word: word.clone(),
            frequency: *freq,
            is_candidate: possible_words.contains(word),
        })
        .collect();

    #[cfg(not(target_arch = "wasm32"))]
    let entities: Vec<WordleEntity> = word_dictionary
        .par_iter()
        .map(|(word, freq)| WordleEntity {
            entropy: entropy_by_word(word, &possible_words),
            word: word.clone(),
            frequency: *freq,
            is_candidate: possible_words.contains(word),
        })
        .collect();

    entities
}

struct Rule {
    count: HashMap<char, usize>,
    min_count: HashMap<char, usize>,
    exact_positions: HashMap<usize, char>,
    forbidden_positions: Vec<(usize, char)>,
}

impl Rule {
    pub fn new(word: &str, pattern: &[Pattern]) -> Self {
        let mut char_count: HashMap<char, usize> = HashMap::new();
        let mut char_at_least_count: HashMap<char, usize> = HashMap::new();
        let mut char_position_to_match: HashMap<usize, char> = HashMap::new();
        let mut char_position_to_not_match: Vec<(usize, char)> = Vec::new();
        for (key, group) in &pattern
            .iter()
            .enumerate()
            .map(|(index, pat)| (word.chars().nth(index).unwrap(), index, pat))
            .into_group_map_by(|test| test.0)
        {
            if group.iter().any(|test| test.2 == &Pattern::Incorrect) {
                let count = group
                    .iter()
                    .filter(|test| test.2 != &Pattern::Incorrect)
                    .count();
                if let Some(x) = char_count.get_mut(key) {
                    *x = cmp::max(*x, count);
                } else {
                    char_at_least_count.remove(key);
                    char_count.insert(*key, count);
                }
            } else {
                let count = group.len();
                if let Some(x) = char_at_least_count.get_mut(key) {
                    *x = cmp::max(*x, count);
                } else {
                    char_at_least_count.insert(*key, count);
                }
            }
            for grp in group {
                match grp.2 {
                    Pattern::Incorrect | Pattern::Misplaced => {
                        char_position_to_not_match.push((grp.1, grp.0));
                    }
                    Pattern::Correct => {
                        char_position_to_match.insert(grp.1, grp.0);
                    }
                }
            }
        }
        Self {
            count: char_count,
            min_count: char_at_least_count,
            exact_positions: char_position_to_match,
            forbidden_positions: char_position_to_not_match,
        }
    }

    fn Is_Word_Conform(&self, word: &str) -> bool {
        self.exact_positions
            .iter()
            .all(|(pos, char)| word.chars().nth(*pos) == Some(*char))
            && self
                .forbidden_positions
                .iter()
                .all(|(pos, char)| word.chars().nth(*pos) != Some(*char))
            && self
                .count
                .iter()
                .all(|(char, count)| word.chars().filter(|c| c == char).count() == *count)
            && self
                .min_count
                .iter()
                .all(|(char, count)| word.chars().filter(|c| c == char).count() >= *count)
    }
}

#[cfg(test)]
mod tests;
