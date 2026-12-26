//! What depends on what, however long the chain is.

/// Groups the nodes that can reach each other. Each group comes after all those to which it leads. The
/// edges of a node are the positions of the nodes to which it leads.
pub fn components(edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NEW: usize = usize::MAX;
    // The algorithm of Tarjan, without recursion.
    let mut order = vec![NEW; edges.len()];
    let mut lowest = vec![0; edges.len()];
    let mut is_open = vec![false; edges.len()];
    let mut open = Vec::new();
    let mut found = Vec::new();
    let mut count = 0;
    for start in 0..edges.len() {
        if order[start] != NEW {
            continue;
        }
        // Each node with how many of its edges have been followed.
        let mut path = vec![(start, 0)];
        while let Some((node, followed)) = path.last_mut() {
            let node = *node;
            if *followed == 0 {
                order[node] = count;
                lowest[node] = count;
                count += 1;
                open.push(node);
                is_open[node] = true;
            }
            if let Some(next) = edges[node].get(*followed) {
                *followed += 1;
                if order[*next] == NEW {
                    path.push((*next, 0));
                } else if is_open[*next] {
                    lowest[node] = lowest[node].min(order[*next]);
                }
                continue;
            }
            path.pop();
            if let Some((parent, _)) = path.last() {
                lowest[*parent] = lowest[*parent].min(lowest[node]);
            }
            if lowest[node] == order[node] {
                let first = open.iter().rposition(|other| *other == node);
                let group = open.split_off(first.expect("it is still open"));
                group.iter().for_each(|node| is_open[*node] = false);
                found.push(group);
            }
        }
    }
    found
}

/// Whether the nodes of a component depend on themselves.
pub fn is_cycle(edges: &[Vec<usize>], component: &[usize]) -> bool {
    component.len() > 1 || edges[component[0]].contains(&component[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_are_found_and_the_rest_is_in_order() {
        // 0 leads to a cycle of 1, 2 and 3, which leads to 4, and 5 leads to itself.
        let edges = [vec![1], vec![2], vec![3], vec![1, 4], vec![], vec![5]];
        let mut found = components(&edges);
        found.iter_mut().for_each(|group| group.sort());
        assert_eq!(found, [vec![4], vec![1, 2, 3], vec![0], vec![5]]);
        let cycles: Vec<_> = found.iter().map(|group| is_cycle(&edges, group)).collect();
        assert_eq!(cycles, [false, true, false, true]);
    }
}
