//! Check whether all comparable bank rows can share their outstanding invoices.
//! Each new row supplies its residual demand. A path through an earlier row
//! can move that row to another eligible invoice. No inferred split is emitted.
//! The search is iterative and only visits the connected part of the register.

use super::Available;
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Default)]
pub(super) struct Balances<'a> {
    invoices: BTreeMap<(&'a str, bool), usize>,
    edges: Vec<Vec<Edge>>,
}

#[derive(Clone)]
struct Edge {
    to: usize,
    reverse: usize,
    capacity: i128,
}

const SINK: usize = 0;

impl<'a> Balances<'a> {
    fn node(&mut self) -> usize {
        self.edges.push(Vec::new());
        self.edges.len() - 1
    }

    fn connect(&mut self, from: usize, to: usize, capacity: i128) {
        let reverse = self.edges[to].len();
        let backward = self.edges[from].len();
        self.edges[from].push(Edge {
            to,
            reverse,
            capacity,
        });
        self.edges[to].push(Edge {
            to: from,
            reverse: backward,
            capacity: 0,
        });
    }

    pub(super) fn allocate(
        &mut self,
        offers: &[Available<'a>],
        incoming: bool,
        mut demand: i128,
    ) -> bool {
        if self.edges.is_empty() {
            self.node();
        }
        let source = self.node();
        for offer in offers {
            let key = (offer.id, incoming);
            let invoice = if let Some(&node) = self.invoices.get(&key) {
                node
            } else {
                let node = self.node();
                self.invoices.insert(key, node);
                self.connect(node, SINK, offer.invoice);
                node
            };
            self.connect(source, invoice, offer.row);
        }

        // Every augmentation preserves already funded rows. Each edge and
        // its reverse share one capacity, so their sum never exceeds i128.
        while demand > 0 {
            let mut queue = VecDeque::from([source]);
            let mut previous = BTreeMap::new();
            'search: while let Some(node) = queue.pop_front() {
                for (idx, edge) in self.edges[node].iter().enumerate() {
                    if edge.capacity <= 0 || edge.to == source || previous.contains_key(&edge.to) {
                        continue;
                    }
                    previous.insert(edge.to, (node, idx));
                    if edge.to == SINK {
                        break 'search;
                    }
                    queue.push_back(edge.to);
                }
            }
            if !previous.contains_key(&SINK) {
                return false;
            }
            let mut node = SINK;
            let mut amount = demand;
            while node != source {
                let (from, idx) = previous[&node];
                amount = amount.min(self.edges[from][idx].capacity);
                node = from;
            }
            node = SINK;
            while node != source {
                let (from, idx) = previous[&node];
                let edge = &mut self.edges[from][idx];
                edge.capacity -= amount;
                let reverse = edge.reverse;
                self.edges[node][reverse].capacity += amount;
                node = from;
            }
            demand -= amount;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(id: &str, capacity: i128) -> Available<'_> {
        Available {
            id,
            row: capacity,
            invoice: capacity,
        }
    }

    #[test]
    fn earlier_grouped_receipts_can_move_along_an_alternating_chain() {
        let mut balances = Balances::default();
        for (one, two) in [("a", "b"), ("b", "c"), ("c", "d")] {
            assert!(balances.allocate(&[limit(one, 10), limit(two, 10)], true, 10));
        }
        assert!(balances.allocate(&[limit("a", 10)], true, 10));
        assert!(balances.allocate(&[limit("d", 10)], false, 10));
        assert!(!balances.allocate(&[limit("d", 10)], true, 1));
    }

    #[test]
    fn small_grouped_imports_match_exhaustive_integer_splits() {
        // Three deposits, two invoices. Enumerate all row-specific caps,
        // varying demands, a zero limit and both processing orders.
        for mask in 0..64 {
            for x in 1..=3 {
                for y in 1..=3 {
                    for z in 1..=3 {
                        let caps: [(i128, i128); 3] = std::array::from_fn(|i| {
                            (
                                if mask & (1 << (2 * i)) == 0 { 0 } else { 2 },
                                if mask & (1 << (2 * i + 1)) == 0 { 1 } else { 3 },
                            )
                        });
                        let expected = (0..=x).any(|a| {
                            (0..=y).any(|b| {
                                (0..=z).any(|c| {
                                    let total = a + b + c;
                                    total <= 3
                                        && x + y + z - total <= 4
                                        && [(a, x - a), (b, y - b), (c, z - c)]
                                            .into_iter()
                                            .zip(caps)
                                            .all(|((left, right), (l, r))| left <= l && right <= r)
                                })
                            })
                        });
                        for order in [[0, 1, 2], [2, 1, 0]] {
                            let mut balances = Balances::default();
                            let actual = order.into_iter().all(|i| {
                                let (l, r) = caps[i];
                                balances.allocate(
                                    &[
                                        Available {
                                            row: l,
                                            ..limit("a", 3)
                                        },
                                        Available {
                                            row: r,
                                            ..limit("b", 4)
                                        },
                                    ],
                                    true,
                                    [x, y, z][i],
                                )
                            });
                            assert_eq!(actual, expected);
                        }
                    }
                }
            }
        }
    }
}
