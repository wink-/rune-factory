use std::ops::Range;

/// A normalized search shared by row filtering and visible text decoration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchQuery {
    terms: Vec<String>,
}

impl SearchQuery {
    pub fn all_terms(text: &str) -> Self {
        Self {
            terms: text.split_whitespace().map(str::to_lowercase).collect(),
        }
    }

    pub fn phrase(text: &str) -> Self {
        let text = text.trim();
        if text.is_empty() {
            return Self::default();
        }
        Self {
            terms: vec![text.to_lowercase()],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub(crate) fn matches(&self, key: &str) -> bool {
        self.terms.iter().all(|term| key.contains(term))
    }

    /// Extending terms or appending new ones can only remove matches.
    pub(crate) fn narrows(&self, previous: &Self) -> bool {
        !previous.is_empty()
            && self.terms.len() >= previous.terms.len()
            && self
                .terms
                .iter()
                .zip(&previous.terms)
                .all(|(new, old)| new.contains(old))
    }

    /// Non-overlapping UTF-8 byte ranges in the original cell. Only called for
    /// visible cells. A term can match more than once, including overlapping hits.
    pub fn ranges(&self, value: &str) -> Vec<Range<usize>> {
        if self.is_empty() || value.is_empty() {
            return vec![];
        }
        let lower = value.to_lowercase();
        let mut hits = Vec::new();
        for term in &self.terms {
            let mut start = 0;
            while let Some(offset) = lower[start..].find(term) {
                let at = start + offset;
                hits.push(at..at + term.len());
                start = lower.ceil_char_boundary(at + 1);
            }
        }
        if hits.is_empty() {
            return hits;
        }
        if !value.is_ascii() {
            // Lowercasing can expand a scalar (İ → i plus a combining dot)
            // or shrink its encoding (K → k). Map both ends back to the source.
            let mut offsets = Vec::with_capacity(lower.len());
            for (at, ch) in value.char_indices() {
                let len: usize = ch.to_lowercase().map(char::len_utf8).sum();
                offsets.extend(std::iter::repeat_n(at..at + ch.len_utf8(), len));
            }
            for hit in &mut hits {
                *hit = offsets[hit.start].start..offsets[hit.end - 1].end;
            }
        }
        hits.sort_unstable_by_key(|r| r.start);
        hits.dedup_by(|next, prev| {
            if next.start > prev.end {
                return false;
            }
            prev.end = prev.end.max(next.end);
            true
        });
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matched_fragments_preserve_the_original_text() {
        let q = SearchQuery::all_terms("OFF   port");
        assert_eq!(q.ranges("Aster Office"), vec![6..9]);
        assert_eq!(q.ranges("Portland"), vec![0..4]);
        assert_eq!(q.ranges("offshore port office"), vec![0..3, 9..13, 14..17]);
        assert_eq!(
            SearchQuery::all_terms("ana an banana").ranges("Banana"),
            vec![0..6]
        );
        assert_eq!(SearchQuery::all_terms("ana").ranges("Banana"), vec![1..6]);
        assert!(
            SearchQuery::phrase("off port")
                .ranges("Aster Office")
                .is_empty()
        );
        assert_eq!(
            SearchQuery::phrase(" In Tran ").ranges("In transit"),
            vec![0..7]
        );
        assert!(SearchQuery::all_terms("  ").ranges("Office").is_empty());
    }

    #[test]
    fn offsets_follow_unicode_case_changes() {
        let text = "İ Kilo Montréal";
        let hits = SearchQuery::all_terms("i k ÉAL").ranges(text);
        assert_eq!(
            hits.into_iter().map(|r| &text[r]).collect::<Vec<_>>(),
            ["İ", "Ki", "éal"]
        );
    }
}
