// Case-insensitive ASCII Aho-Corasick multi-pattern matcher.
// Finds the lowest-priority-ID matching pattern in a single O(L) byte pass
// with zero per-query heap allocations.

use std::collections::VecDeque;

#[inline(always)]
pub fn fold_ascii(b: u8) -> u8 {
    if b.is_ascii_uppercase() {
        b + 32
    } else {
        b
    }
}

struct Node {
    // Small sorted transition list; root uses direct 256-entry table for O(1) first-byte dispatch.
    edges: Vec<(u8, u32)>,
    fail: u32,
    best_id: u16, // u16::MAX means no match
}

pub struct AhoCorasick {
    nodes: Vec<Node>,
    root_next: [u32; 256],
}

impl AhoCorasick {
    /// Builds an automaton from `(pattern, category_id)` pairs.
    /// Lower `category_id` takes priority when multiple patterns match.
    pub fn build<'a, I>(patterns: I) -> Self
    where
        I: IntoIterator<Item = (&'a str, u16)>,
    {
        let mut nodes = vec![Node {
            edges: Vec::new(),
            fail: 0,
            best_id: u16::MAX,
        }];

        for (pat, id) in patterns {
            if pat.is_empty() {
                continue;
            }
            let mut cur = 0usize;
            for &raw in pat.as_bytes() {
                let ch = fold_ascii(raw);
                let next = match nodes[cur].edges.binary_search_by_key(&ch, |&(k, _)| k) {
                    Ok(idx) => nodes[cur].edges[idx].1 as usize,
                    Err(insert_pos) => {
                        let new_idx = nodes.len() as u32;
                        nodes.push(Node {
                            edges: Vec::new(),
                            fail: 0,
                            best_id: u16::MAX,
                        });
                        nodes[cur].edges.insert(insert_pos, (ch, new_idx));
                        new_idx as usize
                    }
                };
                cur = next;
            }
            if id < nodes[cur].best_id {
                nodes[cur].best_id = id;
            }
        }

        // Build failure links via BFS and propagate minimum matching category_id.
        let mut root_next = [0u32; 256];
        let mut queue = VecDeque::new();
        for &(ch, child) in &nodes[0].edges {
            root_next[ch as usize] = child;
            queue.push_back(child as usize);
        }

        while let Some(u) = queue.pop_front() {
            let edge_count = nodes[u].edges.len();
            for e in 0..edge_count {
                let (ch, v_u32) = nodes[u].edges[e];
                let v = v_u32 as usize;
                let mut f = nodes[u].fail as usize;
                let fail_target = loop {
                    if f == 0 {
                        break root_next[ch as usize];
                    }
                    if let Ok(idx) = nodes[f].edges.binary_search_by_key(&ch, |&(k, _)| k) {
                        break nodes[f].edges[idx].1;
                    }
                    f = nodes[f].fail as usize;
                };
                nodes[v].fail = fail_target;
                let inherited = nodes[fail_target as usize].best_id;
                if inherited < nodes[v].best_id {
                    nodes[v].best_id = inherited;
                }
                queue.push_back(v);
            }
        }

        Self { nodes, root_next }
    }

    #[inline(always)]
    fn step(&self, mut state: u32, ch: u8) -> u32 {
        loop {
            if state == 0 {
                return self.root_next[ch as usize];
            }
            let edges = &self.nodes[state as usize].edges;
            // Linear scan beats binary search for tiny edge fanout (typical <= 6).
            if edges.len() <= 8 {
                for &(k, next) in edges {
                    if k == ch {
                        return next;
                    }
                }
            } else if let Ok(idx) = edges.binary_search_by_key(&ch, |&(k, _)| k) {
                return edges[idx].1;
            }
            state = self.nodes[state as usize].fail;
        }
    }

    /// Scans `title`, a virtual space separator, and `domain` in one O(L) pass
    /// without allocating a concatenated string, returning the lowest-priority matching ID.
    pub fn find_best_two(&self, a: &str, b: &str) -> Option<u16> {
        let mut state: u32 = 0;
        let mut best: u16 = u16::MAX;

        for &raw in a.as_bytes() {
            state = self.step(state, fold_ascii(raw));
            let hit = self.nodes[state as usize].best_id;
            if hit < best {
                best = hit;
                if best == 0 {
                    return Some(0);
                }
            }
        }

        if !b.is_empty() {
            state = self.step(state, b' ');
            let hit = self.nodes[state as usize].best_id;
            if hit < best {
                best = hit;
                if best == 0 {
                    return Some(0);
                }
            }

            for &raw in b.as_bytes() {
                state = self.step(state, fold_ascii(raw));
                let hit = self.nodes[state as usize].best_id;
                if hit < best {
                    best = hit;
                    if best == 0 {
                        return Some(0);
                    }
                }
            }
        }

        if best == u16::MAX {
            None
        } else {
            Some(best)
        }
    }
}

/// Fast ASCII case-insensitive substring check without allocating.
#[inline]
pub fn contains_ascii_ci(haystack: &[u8], needle_lower: &[u8]) -> bool {
    let nlen = needle_lower.len();
    if nlen == 0 {
        return true;
    }
    if haystack.len() < nlen {
        return false;
    }
    let first = needle_lower[0];
    let limit = haystack.len() - nlen;
    let mut i = 0;
    while i <= limit {
        if fold_ascii(haystack[i]) == first {
            let mut matched = true;
            let mut j = 1;
            while j < nlen {
                if fold_ascii(haystack[i + j]) != needle_lower[j] {
                    matched = false;
                    break;
                }
                j += 1;
            }
            if matched {
                return true;
            }
        }
        i += 1;
    }
    false
}
