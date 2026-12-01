//! Suggesting the closest candidate name.

/// Returns the closest candidate to `name`, if any candidate is close enough.
pub(super) fn closest<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<String> {
    let mut best: Option<(&str, usize)> = None;

    for candidate in candidates {
        let distance = edit_distance(name, candidate);

        if best.is_none_or(|(_, best_distance)| distance < best_distance) {
            best = Some((candidate, distance));
        }
    }

    let (candidate, distance) = best?;
    let longest = name.chars().count().max(candidate.chars().count());

    (distance <= 2 && distance * 2 < longest).then(|| candidate.to_owned())
}

fn edit_distance(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();

    let mut previous: Vec<usize> = (0..=right.len()).collect();

    for (i, left_character) in left.iter().enumerate() {
        let mut current = vec![i + 1];

        for (j, right_character) in right.iter().enumerate() {
            let substitution = previous[j] + usize::from(left_character != right_character);
            let insertion = current[j] + 1;
            let deletion = previous[j + 1] + 1;

            current.push(substitution.min(insertion).min(deletion));
        }

        previous = current;
    }

    previous[right.len()]
}
