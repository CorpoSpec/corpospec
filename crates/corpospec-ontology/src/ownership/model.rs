//! Voting perimeter, path interests, acquisition entries and attribution.
use super::*;
use trial::{Totals, Trials};

const BPS: i128 = 10_000;
const DEPTH: u8 = 5;
const SCALE: i128 = BPS.pow(DEPTH as u32);

struct Node<'a> {
    id: &'a str,
    method: Method,
    economic: u32,
    votes: u32,
    fraction: i128,
    joint: Option<&'a str>,
    holdings: Vec<(&'a Interest, i128)>,
}

fn graph<'a>(
    plan: &'a Ownership,
    trials: &Trials<'a>,
    docs: &mut BTreeSet<&'a str>,
) -> Result<Vec<Node<'a>>> {
    let mut pending: BTreeMap<_, Vec<&Interest>> =
        trials.keys().map(|&id| (id, Vec::new())).collect();
    let mut joint = BTreeMap::new();
    for j in &plan.joint_ventures {
        check(
            j.entity != plan.parent
                && trials.contains_key(j.entity.as_str())
                && joint
                    .insert(j.entity.as_str(), j.evidence.as_str())
                    .is_none(),
            "invalid joint control declaration",
        )?;
        document(docs, &j.evidence)?;
    }
    let mut stakes = BTreeSet::new();
    let mut accounts = BTreeSet::new();
    for edge in &plan.interests {
        let (owner, target) = (edge.owner.as_str(), edge.investee.as_str());
        check(
            owner != target
                && target != plan.parent
                && trials.contains_key(owner)
                && trials.contains_key(target)
                && stakes.insert((owner, target))
                && accounts.insert((owner, edge.account.as_str())),
            "each holding needs distinct parties and its own investment account",
        )?;
        let cost = exact(edge.cost.into())?;
        check(
            (1..=10000).contains(&edge.economic_bps)
                && edge.voting_bps <= 10000
                && trials[owner]
                    .balances
                    .get(edge.account.as_str())
                    .is_some_and(|a| a.kind == Kind::Investment && a.opening == cost),
            "check percentages and reconcile the investment account to acquisition cost",
        )?;
        check(
            i128::from(cost) * BPS
                >= i128::from(trials[target].opening_equity) * i128::from(edge.economic_bps),
            "bargain purchases need a separate valuation",
        )?;
        document(docs, &edge.evidence)?;
        pending
            .get_mut(target)
            .ok_or(Invalid("missing investee"))?
            .push(edge);
    }
    for (&owner, t) in trials {
        for (&id, a) in &t.balances {
            check(
                a.kind != Kind::Investment || accounts.contains(&(owner, id)),
                "unassigned investment account",
            )?;
        }
    }
    let mut order = Vec::new();
    let mut owners = BTreeMap::new();
    while !pending.is_empty() {
        let id = pending
            .iter()
            .find(|(_, edges)| edges.iter().all(|e| owners.contains_key(e.owner.as_str())))
            .map(|(&key, _)| key)
            .ok_or(Invalid("cyclic ownership graph"))?;
        let mut edges = pending
            .remove(id)
            .ok_or(Invalid("unknown ownership node"))?;
        edges.sort_by_key(|e| e.owner.as_str());
        let root = id == plan.parent;
        check(
            root || !edges.is_empty(),
            "every investee must be reachable from the parent",
        )?;
        let mut economic = if root { 10000 } else { 0 };
        let mut votes = economic;
        let mut fraction = if root { SCALE } else { 0 };
        let mut depth = 0;
        let mut holdings = Vec::new();
        for edge in edges {
            let &(level, parent_share, controlled) = owners
                .get(edge.owner.as_str())
                .ok_or(Invalid("missing owner"))?;
            check(
                controlled,
                "equity-method entities cannot direct further votes",
            )?;
            depth = depth.max(level + 1);
            check(depth <= DEPTH, "ownership paths support up to five edges")?;
            // Each path of length k is an exact multiple of 10000^(5-k).
            let share = parent_share * i128::from(edge.economic_bps) / BPS;
            fraction += share;
            economic += edge.economic_bps;
            votes += edge.voting_bps;
            holdings.push((edge, share));
        }
        check(
            economic <= 10000 && votes <= 10000,
            "economic or voting interests exceed 100%",
        )?;
        let joint = joint.get(id).copied();
        let method = if root {
            Method::Parent
        } else if joint.is_some() {
            check(
                votes == 5000,
                "joint control requires an evidenced 50% voting block",
            )?;
            Method::JointVenture
        } else if votes > 5000 {
            Method::Subsidiary
        } else {
            check(
                votes >= 2000,
                "passive investments are outside this profile",
            )?;
            Method::Associate
        };
        check(
            method.consolidated() || trials[id].links.is_empty(),
            "internal eliminations require two fully consolidated parties",
        )?;
        owners.insert(id, (depth, fraction, method.consolidated()));
        order.push(Node {
            id,
            method,
            economic,
            votes,
            fraction,
            joint,
            holdings,
        });
    }
    Ok(order)
}

fn decimal(fraction: i128) -> String {
    if fraction == SCALE {
        return "1".into();
    }
    format!("0.{fraction:020}").trim_end_matches('0').to_owned()
}

fn nearest(n: i128, d: i128) -> i128 {
    let whole = n / d;
    let twice = (n % d).abs() * 2;
    if twice > d || (twice == d && whole % 2 != 0) {
        whole + n.signum()
    } else {
        whole
    }
}

// Round the direct group's share only once. Assign remaining minor units to
// the largest fractional claims, breaking ties in stable owner order.
fn allocate(node: &Node<'_>, income: i64) -> Vec<i128> {
    let total = i128::from(income).abs();
    let mut shares = Vec::new();
    let mut remainders = Vec::new();
    for (index, (edge, _)) in node.holdings.iter().enumerate() {
        let scaled = total * i128::from(edge.economic_bps);
        shares.push(scaled / BPS);
        remainders.push((-(scaled % BPS), index));
    }
    remainders.sort_unstable();
    let target = nearest(total * i128::from(node.economic), BPS);
    let residual = target - shares.iter().sum::<i128>();
    for (_, index) in remainders.into_iter().take(residual as usize) {
        shares[index] += 1;
    }
    for share in &mut shares {
        *share *= i128::from(income.signum());
    }
    shares
}

#[derive(Default)]
struct Group<'a> {
    totals: Totals,
    pickup: BTreeMap<&'a str, i128>,
    entries: Vec<Elimination>,
    interests: Vec<Holding>,
    goodwill: i128,
    carrying: i128,
    parent_equity: i128,
    outside_equity: i128,
    parent_income: i128,
    outside_income: i128,
}

impl<'a> Group<'a> {
    fn book(&mut self, node: &Node<'a>, t: &trial::Trial<'_>) -> Result<(i64, i64)> {
        let opening = i128::from(t.opening_equity);
        let mut goodwill = 0;
        let mut outside = 0;
        if node.method.consolidated() {
            self.totals.cash += t.totals.cash;
            self.totals.assets += t.totals.assets;
            self.totals.liabilities += t.totals.liabilities;
            self.totals.revenue += t.totals.revenue;
            self.totals.expenses += t.totals.expenses;
            if node.method == Method::Parent {
                self.parent_equity = opening;
            } else {
                let cost = node
                    .holdings
                    .iter()
                    .map(|(e, _)| i128::from(e.cost))
                    .sum::<i128>();
                let acquired = nearest(opening * i128::from(node.economic), BPS);
                goodwill = cost - acquired;
                outside = opening - acquired;
                self.totals.assets += goodwill - cost;
                self.goodwill += goodwill;
                self.outside_equity += outside;
                self.entries.push(Elimination::Acquisition {
                    investee: node.id.into(),
                    debit_opening_equity: t.opening_equity,
                    debit_goodwill: exact(goodwill)?,
                    credit_investments: exact(cost)?,
                    credit_nci: exact(outside)?,
                });
            }
        }
        let income = if node.method.consolidated() {
            vec![0; node.holdings.len()]
        } else {
            allocate(node, t.income)
        };
        for ((interest, fraction), share) in node.holdings.iter().zip(income) {
            let carrying = if node.method.consolidated() {
                0
            } else {
                let value = i128::from(interest.cost) + share;
                check(value >= 0, "equity-method loss exceeds this holder's cost")?;
                self.carrying += value;
                self.totals.assets += share;
                *self.pickup.entry(&interest.owner).or_default() += share;
                value
            };
            self.interests.push(Holding {
                interest: (*interest).clone(),
                parent_economic_fraction: decimal(*fraction),
                equity_method_income: exact(share)?,
                carrying_value: exact(carrying)?,
            });
        }
        Ok((exact(goodwill)?, exact(outside)?))
    }

    fn statements(&self) -> Result<Statements> {
        let t = &self.totals;
        let pickup = self.pickup.values().sum::<i128>();
        let income = t.revenue - t.expenses + pickup;
        let parent = self.parent_equity + self.parent_income;
        let nci = self.outside_equity + self.outside_income;
        let difference = t.assets - t.liabilities - parent - nci;
        check(
            difference == 0 && income == self.parent_income + self.outside_income,
            "group balances or income attribution do not reconcile",
        )?;
        Ok(Statements {
            cash: exact(t.cash)?,
            assets: exact(t.assets)?,
            liabilities: exact(t.liabilities)?,
            goodwill: exact(self.goodwill)?,
            equity_method_investments: exact(self.carrying)?,
            revenue: exact(t.revenue)?,
            expenses: exact(t.expenses)?,
            equity_method_income: exact(pickup)?,
            net_income: exact(income)?,
            parent_income: exact(self.parent_income)?,
            nci_income: exact(self.outside_income)?,
            parent_equity: exact(parent)?,
            nci_equity: exact(nci)?,
            equity: exact(parent + nci)?,
            difference: exact(difference)?,
        })
    }
}

pub(super) fn close<'a>(
    plan: &'a Ownership,
    mut trials: Trials<'a>,
    docs: &mut BTreeSet<&'a str>,
) -> Result<Report> {
    let order = graph(plan, &trials, docs)?;
    let mut group = Group::default();
    let mut acquisitions = BTreeMap::new();
    for node in &order {
        acquisitions.insert(node.id, group.book(node, &trials[node.id])?);
    }
    trial::eliminate(&trials, docs, &mut group.totals, &mut group.entries)?;
    let mut differences = Vec::new();
    let mut entities = Vec::new();
    let mut postings = Vec::new();
    for node in order {
        let t = trials.remove(node.id).ok_or(Invalid("missing trial"))?;
        for a in t.balances.values() {
            if a.closing != a.reported {
                differences.push(format!(
                    "{} / {} computed {}, reported {}",
                    node.id, a.account, a.closing, a.reported
                ));
            }
        }
        let (goodwill, opening_nci) = acquisitions[node.id];
        let pickup = group.pickup.get(node.id).copied().unwrap_or_default();
        let (parent, outside) = if node.method.consolidated() {
            postings.extend(t.postings);
            let adjusted = exact(i128::from(t.income) + pickup)?;
            let parent = nearest(i128::from(adjusted) * node.fraction, SCALE);
            let outside = i128::from(adjusted) - parent;
            group.parent_income += parent;
            group.outside_income += outside;
            (parent, outside)
        } else {
            (0, 0)
        };
        entities.push(Entity {
            entity: node.id.into(),
            method: node.method,
            joint_control_evidence: node.joint.map(str::to_owned),
            economic_bps: node.economic,
            voting_bps: node.votes,
            parent_economic_fraction: decimal(node.fraction),
            opening_evidence: t.book.opening_evidence.clone(),
            closing_evidence: t.book.closing_evidence.clone(),
            balances: t.balances.into_values().collect(),
            journals: t.journals,
            native_cash: exact(t.totals.cash)?,
            native_assets: exact(t.totals.assets)?,
            native_liabilities: exact(t.totals.liabilities)?,
            native_revenue: exact(t.totals.revenue)?,
            native_expenses: exact(t.totals.expenses)?,
            opening_equity: t.opening_equity,
            native_income: t.income,
            equity_method_income: exact(pickup)?,
            parent_income: exact(parent)?,
            nci_income: exact(outside)?,
            opening_nci,
            goodwill,
        });
    }
    let statements = group.statements()?;
    let r = &plan.reported;
    for (name, computed, reported) in [
        ("cash", statements.cash, r.cash),
        ("assets", statements.assets, r.assets),
        ("liabilities", statements.liabilities, r.liabilities),
        ("goodwill", statements.goodwill, r.goodwill),
        (
            "equity_method_investments",
            statements.equity_method_investments,
            r.equity_method_investments,
        ),
        ("revenue", statements.revenue, r.revenue),
        ("expenses", statements.expenses, r.expenses),
        (
            "equity_method_income",
            statements.equity_method_income,
            r.equity_method_income,
        ),
        ("parent_income", statements.parent_income, r.parent_income),
        ("nci_income", statements.nci_income, r.nci_income),
        ("parent_equity", statements.parent_equity, r.parent_equity),
        ("nci_equity", statements.nci_equity, r.nci_equity),
    ] {
        exact(reported.into())?;
        if computed != reported {
            differences.push(format!(
                "Group {name} computed {computed}, reported {reported}"
            ));
        }
    }
    Ok(Report {
        version: plan.version,
        id: plan.id.clone(),
        parent: plan.parent.clone(),
        currency: plan.currency.clone(),
        start: plan.start.clone(),
        end: plan.end.clone(),
        entities,
        interests: group.interests,
        eliminations: group.entries,
        statements,
        reported: r.clone(),
        passed: differences.is_empty(),
        differences,
        postings,
    })
}
