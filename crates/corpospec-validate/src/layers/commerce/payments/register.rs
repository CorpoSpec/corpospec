//! Solve independent statement sets separately. Only shared invoice capacity
//! couples two rows. A register with many unrelated refunds should cost the
//! same as checking each of those small groups on its own.
use super::{BTreeMap, Balances, Cash, Check};

#[derive(Default)]
pub(super) struct Register<'a>(pub Vec<Row<'a>>);

pub(super) struct Row<'a> {
    pub path: &'a str,
    pub cash: Cash<'a>,
    pub amount: i128,
}

impl<'a> Row<'a> {
    fn invoices(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.cash
            .incoming
            .open
            .iter()
            .chain(&self.cash.outgoing.open)
            .map(|entry| entry.id)
            .chain(self.cash.unsigned.iter().map(|leg| leg.id))
    }
}

impl Register<'_> {
    pub(super) fn check(&self, errors: &mut Vec<String>) {
        let mut linked = BTreeMap::<_, Vec<usize>>::new();
        for (i, row) in self.0.iter().enumerate() {
            for id in row.invoices() {
                linked.entry(id).or_default().push(i);
            }
        }
        let mut seen = vec![false; self.0.len()];
        for start in 0..self.0.len() {
            if seen[start] {
                continue;
            }
            let mut queue = vec![start];
            let mut group = Vec::new();
            while let Some(i) = queue.pop() {
                if std::mem::replace(&mut seen[i], true) {
                    continue;
                }
                let row = &self.0[i];
                group.push(row);
                for id in row.invoices() {
                    if let Some(neighbors) = linked.remove(id) {
                        queue.extend(neighbors);
                    }
                }
            }
            if let Err(path) = feasible(&group) {
                Check { path, errors }.require(
                    false,
                    "invoice allocations or payment direction disagree with available bank amount",
                );
            }
        }
    }
}

// Fund ordinary rows once. Each trial only needs to extend the resulting
// residual network. Reverse edges may still reassign any previous split.
fn feasible<'a>(rows: &[&Row<'a>]) -> Result<(), &'a str> {
    let mut balances = Balances::default();
    let mut disputed = Vec::new();
    let mut legs = 0;
    for row in rows {
        if row.cash.unsigned.is_empty() {
            if !row.cash.permits(row.amount, &mut balances) {
                return Err(row.path);
            }
        } else {
            legs += row.cash.unsigned.len();
            disputed.push(*row);
        }
    }
    if disputed.is_empty() {
        return Ok(());
    }

    // Above this limit reserve directions forced on each row and test
    // necessary bounds. Never allocate exponentially many assignments.
    let exact = legs <= super::directions::MAX_SIGNS;
    let attempts = if exact { 1_usize << legs } else { 1 };
    let mut failed = disputed[0].path;
    'trial: for mut signs in 0..attempts {
        let mut trial = balances.clone();
        for row in &disputed {
            let mut cash = row.cash.clone();
            let mask = if exact {
                let pattern = signs;
                signs >>= cash.unsigned.len();
                Some(pattern)
            } else {
                None
            };
            if !cash.resolve_credits(row.amount, &mut trial, mask)
                || !cash.permits(row.amount, &mut trial)
            {
                failed = row.path;
                continue 'trial;
            }
        }
        return Ok(());
    }
    Err(failed)
}
