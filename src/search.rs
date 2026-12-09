use crate::catalog::Application;
use unicode_normalization::UnicodeNormalization;

pub fn rank(query: &str, applications: &[Application], limit: usize) -> Vec<usize> {
    let normalized_query = normalize(query);
    if normalized_query.is_empty() || limit == 0 {
        return Vec::new();
    }

    let terms: Vec<&str> = normalized_query.split_whitespace().collect();
    if terms.is_empty() {
        return Vec::new();
    }

    let mut ranked = Vec::new();
    for (index, application) in applications.iter().enumerate() {
        let name = normalize(&application.name);
        let score = if name == normalized_query {
            Some(0)
        } else {
            terms.iter().try_fold(0usize, |total, term| {
                term_score(term, &name).map(|score| total.saturating_add(score))
            })
        };

        if let Some(score) = score {
            ranked.push((index, score, name));
        }
    }

    ranked.sort_by(|left, right| {
        left.1
            .cmp(&right.1)
            .then_with(|| left.2.cmp(&right.2))
            .then_with(|| left.0.cmp(&right.0))
    });
    ranked
        .into_iter()
        .take(limit)
        .map(|(index, _, _)| index)
        .collect()
}

fn normalize(value: &str) -> String {
    value
        .nfkc()
        .flat_map(char::to_lowercase)
        .collect::<String>()
}

fn term_score(term: &str, name: &str) -> Option<usize> {
    if name == term {
        return Some(0);
    }

    if name.starts_with(term) {
        return Some(10);
    }

    if let Some(word_index) = name
        .split_whitespace()
        .position(|word| word.starts_with(term))
    {
        return Some(20 + word_index);
    }

    if let Some(position) = name.find(term) {
        return Some(30 + position);
    }

    if let Some(gaps) = subsequence_gaps(term, name) {
        return Some(50 + gaps);
    }

    let term_length = term.chars().count();
    let max_distance = if term_length < 4 {
        0
    } else {
        (term_length / 3).clamp(1, 2)
    };

    name.split_whitespace()
        .map(|word| levenshtein(term, word))
        .filter(|distance| *distance <= max_distance)
        .min()
        .map(|distance| 70 + distance * 10)
}

fn subsequence_gaps(needle: &str, haystack: &str) -> Option<usize> {
    let mut haystack_chars = haystack.chars().enumerate();
    let mut previous_position = None;
    let mut gaps = 0;

    for wanted in needle.chars() {
        let position =
            haystack_chars.find_map(|(position, actual)| (actual == wanted).then_some(position))?;

        if let Some(previous) = previous_position {
            gaps += position.saturating_sub(previous + 1);
        }
        previous_position = Some(position);
    }

    Some(gaps)
}

fn levenshtein(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0; right.len() + 1];

    for (left_index, left_char) in left.iter().enumerate() {
        current[0] = left_index + 1;
        for (right_index, right_char) in right.iter().enumerate() {
            let substitution_cost = if left_char == right_char { 0 } else { 1 };
            current[right_index + 1] = (previous[right_index + 1] + 1)
                .min(current[right_index] + 1)
                .min(previous[right_index] + substitution_cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }

    previous[right.len()]
}
